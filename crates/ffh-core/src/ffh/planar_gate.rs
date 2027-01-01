//! The Sheaim's Planar Gate (docs/PORTING.md, "Changes from FFH2"): the gate calls the creature its
//! owner chose for it, once its charge is full. The Armageddon counter and every seal the owner broke
//! with a unit of its own speed the charge and raise how many gate creatures the owner may have, and
//! Armageddon itself does so once more. The gates outside the Sheaim's cities are `ffh::wild_gate`'s.
//! Nothing here draws a random number.

use ffh_data::*;

use crate::game::Game;
use crate::ids::*;

/// The creatures a Planar Gate can call: the building its city needs (`None`: the gate alone), the
/// creature's class and the creature. The first is what a gate calls until its owner chooses.
pub const PLANAR_GATE_SUMMONS: [(Option<&str>, &str, &str); 7] = [
    (None, "UNITCLASS_CHAOS_MARAUDER", "UNIT_CHAOS_MARAUDER"),
    (Some("BUILDING_GAMBLING_HOUSE"), "UNITCLASS_REVELERS", "UNIT_REVELERS"),
    (Some("BUILDING_MAGE_GUILD"), "UNITCLASS_MOBIUS_WITCH", "UNIT_MOBIUS_WITCH"),
    (Some("BUILDING_PUBLIC_BATHS"), "UNITCLASS_SUCCUBUS", "UNIT_SUCCUBUS"),
    (Some("BUILDING_TEMPLE_OF_THE_VEIL"), "UNITCLASS_TAR_DEMON", "UNIT_TAR_DEMON"),
    (Some("BUILDING_GROVE"), "UNITCLASS_MANTICORE", "UNIT_MANTICORE"),
    (Some("BUILDING_OBSIDIAN_GATE"), "UNITCLASS_MINOTAUR", "UNIT_MINOTAUR"),
];

/// The Armageddon counter values at which every gate charges faster, by half of `PLANAR_GATE_CHARGE`
/// each. Each seal its owner broke ([`Game::player_seals_broken`]) does as much, and makes room for one
/// creature more per gate.
pub const PLANAR_GATE_STEPS: [i32; 3] = [50, 75, 100];
/// The Armageddon counter value from which a city's gate supports one creature more.
pub const PLANAR_GATE_LIMIT_AT: i32 = 75;

/// Once Armageddon has begun: what multiplies every gate's charge a turn, and the creatures more a
/// city's gate supports.
pub const ARMAGEDDON_GATE_RATE: i32 = 2;
pub const ARMAGEDDON_GATE_CREATURES: i32 = 2;

/// The level a Mobius Witch arrives at: her owner picks both her spheres at once.
const WITCH_LEVEL: i32 = 4;
const WITCH_EXPERIENCE: i32 = 14;

/// A city's Planar Gate ([`crate::city::City::planar_gate`]).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanarGate {
    /// What its owner set it to call; `None`: nothing chosen yet.
    pub creature: Option<UnitType>,
    /// What it holds of the creature's `gate_charge`.
    pub charge: i32,
}

/// Why a gate cannot be set to a creature.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GateRefusal {
    /// The city has no Planar Gate, or is another player's.
    NoGate,
    /// No gate calls such a unit.
    NotACreature,
    /// The city lacks this building.
    Building(BuildingType),
}

impl Game {
    /// Steps of [`PLANAR_GATE_STEPS`] the Armageddon counter has reached.
    fn planar_gate_step(&self) -> i32 {
        let counter = self.get_global_counter();
        PLANAR_GATE_STEPS.iter().filter(|&&at| counter >= at).count() as i32
    }

    /// What `steps` steps add to a gate's charge a turn.
    fn planar_gate_step_charge(&self, steps: i32) -> i32 {
        self.d.defines.planar_gate_charge * steps / 2
    }

    /// The charge a turn of player `p`'s gates before Armageddon's part.
    fn planar_gate_base_rate(&self, p: PlayerId) -> i32 {
        self.d.defines.planar_gate_charge + self.planar_gate_step_charge(self.planar_gate_step() + self.player_seals_broken(p))
    }

    /// The charge each gate of player `p` gains a turn, the wild ones too: [`ARMAGEDDON_GATE_RATE`]
    /// times as much once Armageddon has begun.
    pub fn planar_gate_rate(&self, p: PlayerId) -> i32 {
        self.planar_gate_base_rate(p) * if self.armageddon_began() { ARMAGEDDON_GATE_RATE } else { 1 }
    }

    /// The creatures more a gate supports by the Armageddon counter.
    fn planar_gate_limit_step(&self) -> i32 {
        (self.get_global_counter() >= PLANAR_GATE_LIMIT_AT) as i32
    }

    /// The gate creatures player `p` may have per gate, of all kinds together.
    pub fn planar_gate_limit(&self, p: PlayerId) -> i32 {
        self.d.defines.planar_gate_limit + self.planar_gate_limit_step() + self.player_seals_broken(p) + if self.armageddon_began() { ARMAGEDDON_GATE_CREATURES } else { 0 }
    }

    /// What a seal that player `p` breaks adds to each of its gates: the charge a turn as it is now
    /// (doubled during Armageddon), and the creatures.
    pub fn planar_gate_seal_gain(&self, p: PlayerId) -> (i32, i32) {
        let now = self.planar_gate_step() + self.player_seals_broken(p);
        let more = self.planar_gate_step_charge(now + 1) - self.planar_gate_step_charge(now);
        (more * if self.armageddon_began() { ARMAGEDDON_GATE_RATE } else { 1 }, 1)
    }

    pub fn city_has_planar_gate(&self, c: CityId) -> bool {
        self.cities[c].num_real_building[self.d.t::<BuildingType>("BUILDING_PLANAR_GATE")] > 0
    }

    pub fn player_planar_gates(&self, p: PlayerId) -> i32 {
        self.players[p].cities.iter().filter(|&&c| self.city_has_planar_gate(c)).count() as i32
    }

    /// Player `p`'s living gate creatures, of all kinds, those of its wild gates aside.
    pub fn player_gate_creatures(&self, p: PlayerId) -> i32 {
        PLANAR_GATE_SUMMONS.iter().map(|&(_, class, _)| self.players[p].unit_class_count[self.d.t::<UnitClassType>(class)]).sum::<i32>() - self.player_wild_gate_creatures(p)
    }

    /// The most gate creatures player `p`'s gates call: past it they hold their charge.
    pub fn player_gate_creature_limit(&self, p: PlayerId) -> i32 {
        self.planar_gate_limit(p) * self.player_planar_gates(p)
    }

    /// Why city `c`'s gate cannot call `unit`; `None`: it can.
    pub fn city_gate_creature_refusal(&self, c: CityId, unit: UnitType) -> Option<GateRefusal> {
        if !self.city_has_planar_gate(c) {
            return Some(GateRefusal::NoGate);
        }
        let d = self.d;
        let Some(&(building, _, _)) = PLANAR_GATE_SUMMONS.iter().find(|s| d.t::<UnitType>(s.2) == unit) else {
            return Some(GateRefusal::NotACreature);
        };
        let building = d.t::<BuildingType>(building?);
        (self.city_num_building(c, building) <= 0).then_some(GateRefusal::Building(building))
    }

    /// What city `c`'s gate calls: its owner's choice while the city has the building it needs,
    /// else the creature that needs none.
    pub fn city_gate_creature(&self, c: CityId) -> UnitType {
        self.cities[c]
            .planar_gate
            .creature
            .filter(|&u| self.city_gate_creature_refusal(c, u).is_none())
            .unwrap_or_else(|| self.d.t::<UnitType>(PLANAR_GATE_SUMMONS[0].2))
    }

    /// Turns until city `c`'s gate holds the charge of `unit`, from what it holds now.
    pub fn city_gate_turns(&self, c: CityId, unit: UnitType) -> i32 {
        let missing = self.d.units[unit].gate_charge - self.cities[c].planar_gate.charge;
        let rate = self.planar_gate_rate(self.cities[c].owner).max(1);
        ((missing + rate - 1) / rate).max(1)
    }

    /// Player `p` sets the gate of its city `c` to `unit`. The charge is kept.
    pub fn player_set_gate_creature(&mut self, p: PlayerId, c: CityId, unit: UnitType) -> Result<(), GateRefusal> {
        if !self.cities.contains(c) || self.cities[c].owner != p {
            return Err(GateRefusal::NoGate);
        }
        if let Some(why) = self.city_gate_creature_refusal(c, unit) {
            return Err(why);
        }
        self.cities[c].planar_gate.creature = Some(unit);
        Ok(())
    }

    /// The gate's charge a turn and the creature limit, a line each.
    pub fn city_gate_calc(&self, c: CityId) -> Vec<String> {
        let defines = &self.d.defines;
        let (step, more, counter) = (self.planar_gate_step(), self.planar_gate_limit_step(), self.get_global_counter());
        let p = self.cities[c].owner;
        let gates = self.player_planar_gates(p);
        let seals = self.player_seals_broken(p);
        // (`by`: the steps the counter adds.)
        let line = |what: &str, base: i32, by: i32, of: &dyn Fn(i32) -> String, total: i32| {
            let mut sum = format!("{what}: {base}");
            if by > 0 {
                sum.push_str(&format!(" + {} (Armageddon counter {counter})", of(by)));
            }
            if seals > 0 {
                sum.push_str(&format!(" + {} ({seals} {} you broke)", of(seals), if seals == 1 { "seal" } else { "seals" }));
            }
            if by + seals > 0 { format!("{sum} = {total}.") } else { format!("{sum}.") }
        };
        let base_rate = self.planar_gate_base_rate(p);
        let mut out = vec![line("Charge per turn", defines.planar_gate_charge, step, &|steps| format!("{}%", 50 * steps), base_rate)];
        let supported = defines.planar_gate_limit + more + seals;
        let creatures = line("Creatures per gate", defines.planar_gate_limit, more, &|steps| steps.to_string(), supported);
        if self.armageddon_began() {
            out.push(format!("During Armageddon: {} × {ARMAGEDDON_GATE_RATE} = {}.", base_rate, self.planar_gate_rate(p)));
            out.push(creatures);
            out.push(format!("During Armageddon: {supported} + {ARMAGEDDON_GATE_CREATURES} = {}.", self.planar_gate_limit(p)));
        } else {
            out.push(creatures);
        }
        out.push(format!("Limit: {} × {gates} {} = {}.", self.planar_gate_limit(p), if gates == 1 { "gate" } else { "gates" }, self.player_gate_creature_limit(p)));
        out
    }

    /// The turn of city `c`'s gate: it charges, and calls its creature once it holds the charge and
    /// the owner has room for one. At the limit it stays full.
    pub(crate) fn city_do_planar_gate(&mut self, c: CityId) {
        let d = self.d;
        let p = self.cities[c].owner;
        let unit = self.city_gate_creature(c);
        let cost = d.units[unit].gate_charge;
        let held = self.cities[c].planar_gate.charge;
        // A charge saved for a dearer creature is kept, not added to, while a cheaper one is set.
        let charge = (held + self.planar_gate_rate(p)).min(cost.max(held));
        self.cities[c].planar_gate.charge = charge;
        if charge < cost || self.player_gate_creatures(p) >= self.player_gate_creature_limit(p) {
            return;
        }
        self.cities[c].planar_gate.charge = charge - cost;
        let (x, y) = (self.cities[c].x, self.cities[c].y);
        let new_unit = self.player_init_unit(p, unit, x, y, None, Some(DirectionType::DIRECTION_SOUTH));
        if d.units[unit].base.type_ == "UNIT_MOBIUS_WITCH" {
            self.unit_set_level(new_unit, WITCH_LEVEL);
            self.unit_set_experience(new_unit, WITCH_EXPERIENCE, -1);
            self.unit_test_promotion_ready(new_unit);
        }
        let turn = self.game_turn();
        let city = d.text.name(&self.cities[c].name).to_string();
        let name = d.text.name(&d.units[unit].base.description).to_string();
        self.log.msg_at(turn, Some(p), (x, y), || format!("{city}: {name} arrived through the Planar Gate."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate_city() -> (Game, CityId) {
        let d = ffh_data::global();
        let mut setup = crate::setup::GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 7);
        setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_SHEAIM"));
        setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_OS-GABELLA"));
        setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
        setup.players[1].leader = Some(d.t::<LeaderHeadType>("LEADER_EINION"));
        let mut g = Game::new(d, setup);
        g.game_init();
        let site = |q: &PlotIdx| !g.plot_is_water(*q) && !g.plot_is_impassable(*q) && g.map.plots[*q].owner.is_none();
        let (x, y) = g.map.xy(g.map.plot_ids().find(site).expect("a free plot"));
        let c = g.player_init_city(PlayerId(0), x, y, true, true);
        let gate = g.d.t::<BuildingType>("BUILDING_PLANAR_GATE");
        g.city_set_num_real_building(c, gate, 1);
        (g, c)
    }

    fn unit(g: &Game, name: &str) -> UnitType {
        g.d.t::<UnitType>(name)
    }

    #[test]
    fn every_creature_has_a_charge_and_a_building() {
        let d = ffh_data::global();
        for (b, class, u) in PLANAR_GATE_SUMMONS {
            let info = &d.units[d.t::<UnitType>(u)];
            assert!(info.gate_charge > 0, "{u}");
            assert_eq!(info.unit_class_type, Some(d.t::<UnitClassType>(class)), "{u}");
            assert!(b.is_none_or(|b| d.ty::<BuildingType>(b).is_some()));
        }
    }

    #[test]
    fn a_gate_calls_its_creature_when_full_and_holds_its_charge_at_the_limit() {
        let (mut g, c) = gate_city();
        let p = PlayerId(0);
        let marauder = unit(&g, "UNIT_CHAOS_MARAUDER");
        assert_eq!((g.city_gate_creature(c), g.city_gate_turns(c, marauder)), (marauder, 9));
        for turn in 1..=18 {
            assert_eq!(g.player_gate_creatures(p), (turn - 1) / 9);
            g.city_do_planar_gate(c);
        }
        assert_eq!((g.player_gate_creatures(p), g.player_gate_creature_limit(p)), (2, 2));
        for _ in 0..20 {
            g.city_do_planar_gate(c);
        }
        assert_eq!((g.player_gate_creatures(p), g.cities[c].planar_gate.charge), (2, 90));
        // Room again: the full gate calls one at once.
        let lost = g.players[p].units.iter().copied().find(|&u| g.units[u].unit_type == marauder).unwrap();
        g.unit_kill(lost, false, None);
        g.city_do_planar_gate(c);
        assert_eq!((g.player_gate_creatures(p), g.cities[c].planar_gate.charge), (2, 0));
    }

    #[test]
    fn the_armageddon_counter_speeds_the_gate_and_raises_its_limit() {
        let (mut g, c) = gate_city();
        let p = PlayerId(0);
        g.global_counter_limit = 100;
        for (percent, rate, limit) in [(0, 10, 2), (49, 10, 2), (50, 15, 2), (75, 20, 3), (100, 25, 3)] {
            g.global_counter = percent;
            assert_eq!(g.get_global_counter(), percent);
            assert_eq!((g.planar_gate_rate(p), g.planar_gate_limit(p)), (rate, limit), "at {percent}");
        }
        // Armageddon doubles the charge and makes room for two more.
        g.armageddon.began = Some(g.game_turn());
        assert_eq!((g.planar_gate_rate(p), g.planar_gate_limit(p)), (50, 5));
        assert_eq!(
            g.city_gate_calc(c),
            [
                "Charge per turn: 10 + 150% (Armageddon counter 100) = 25.",
                "During Armageddon: 25 × 2 = 50.",
                "Creatures per gate: 2 + 1 (Armageddon counter 100) = 3.",
                "During Armageddon: 3 + 2 = 5.",
                "Limit: 5 × 1 gate = 5.",
            ]
        );
        g.armageddon.began = None;
        g.global_counter = 50;
        assert_eq!(g.city_gate_calc(c), ["Charge per turn: 10 + 50% (Armageddon counter 50) = 15.", "Creatures per gate: 2.", "Limit: 2 × 1 gate = 2."]);
    }

    /// Only the seals its owner broke with a unit of its own: not another's, nor one that broke by
    /// itself, nor one the owner restored.
    #[test]
    fn each_seal_its_owner_broke_speeds_the_gate_and_raises_its_limit() {
        use crate::deck::doom::DoomState;
        let (mut g, c) = gate_city();
        let (p, other) = (PlayerId(0), PlayerId(1));
        g.global_counter_limit = 100;
        g.global_counter = 0;
        for (i, (state, by)) in [(DoomState::Failed, Some(other)), (DoomState::Failed, None), (DoomState::Cleansed, Some(p))].into_iter().enumerate() {
            (g.doom.slots[i].state, g.doom.slots[i].by) = (state, by);
        }
        assert_eq!((g.player_seals_broken(p), g.planar_gate_rate(p), g.planar_gate_limit(p)), (0, 10, 2));
        assert_eq!((g.planar_gate_rate(other), g.planar_gate_limit(other)), (15, 3));
        for (i, rate, limit) in [(3, 15, 3), (4, 20, 4)] {
            assert_eq!(g.planar_gate_seal_gain(p), (5, 1));
            (g.doom.slots[i].state, g.doom.slots[i].by) = (DoomState::Failed, Some(p));
            assert_eq!((g.planar_gate_rate(p), g.planar_gate_limit(p)), (rate, limit));
        }
        assert_eq!(
            g.city_gate_calc(c),
            ["Charge per turn: 10 + 100% (2 seals you broke) = 20.", "Creatures per gate: 2 + 2 (2 seals you broke) = 4.", "Limit: 4 × 1 gate = 4."]
        );
        // Both parts at once, and Armageddon on top.
        g.global_counter = 50;
        g.armageddon.began = Some(g.game_turn());
        assert_eq!((g.planar_gate_rate(p), g.planar_gate_limit(p), g.planar_gate_seal_gain(p)), (50, 6, (10, 1)));
        assert_eq!(
            g.city_gate_calc(c),
            [
                "Charge per turn: 10 + 50% (Armageddon counter 50) + 100% (2 seals you broke) = 25.",
                "During Armageddon: 25 × 2 = 50.",
                "Creatures per gate: 2 + 2 (2 seals you broke) = 4.",
                "During Armageddon: 4 + 2 = 6.",
                "Limit: 6 × 1 gate = 6.",
            ]
        );
        g.armageddon.began = None;
        g.global_counter = 75;
        assert_eq!(g.city_gate_calc(c)[1], "Creatures per gate: 2 + 1 (Armageddon counter 75) + 2 (2 seals you broke) = 5.");
    }

    #[test]
    fn a_creature_needs_its_building_and_a_change_keeps_the_charge() {
        let (mut g, c) = gate_city();
        let (p, manticore, grove) = (PlayerId(0), unit(&g, "UNIT_MANTICORE"), g.d.t::<BuildingType>("BUILDING_GROVE"));
        assert_eq!(g.player_set_gate_creature(p, c, manticore), Err(GateRefusal::Building(grove)));
        assert_eq!(g.player_set_gate_creature(p, c, unit(&g, "UNIT_WARRIOR")), Err(GateRefusal::NotACreature));
        assert_eq!(g.player_set_gate_creature(PlayerId(1), c, manticore), Err(GateRefusal::NoGate));
        g.city_do_planar_gate(c);
        g.city_set_num_real_building(c, grove, 1);
        assert_eq!(g.player_set_gate_creature(p, c, manticore), Ok(()));
        assert_eq!((g.city_gate_creature(c), g.cities[c].planar_gate.charge, g.city_gate_turns(c, manticore)), (manticore, 10, 35));
        // Without the Grove the gate calls Chaos Marauders again.
        g.city_set_num_real_building(c, grove, 0);
        assert_eq!(g.city_gate_creature(c), unit(&g, "UNIT_CHAOS_MARAUDER"));
    }

    #[test]
    fn a_mobius_witch_arrives_with_both_spheres_to_pick() {
        let (mut g, c) = gate_city();
        let p = PlayerId(0);
        let (witch, guild) = (unit(&g, "UNIT_MOBIUS_WITCH"), g.d.t::<BuildingType>("BUILDING_MAGE_GUILD"));
        g.city_set_num_real_building(c, guild, 1);
        g.player_set_gate_creature(p, c, witch).unwrap();
        g.cities[c].planar_gate.charge = 170;
        g.city_do_planar_gate(c);
        let u = g.players[p].units.iter().copied().find(|&u| g.units[u].unit_type == witch).expect("a witch");
        assert_eq!(g.units[u].level, 4);
        let career = g.unit_career(u);
        assert_eq!((career.primary, career.secondary), (None, None));
        // The palace's Death, Chaos and Fire mana.
        assert!(g.units[u].promotion_ready && g.unit_training_options(u).len() >= 2, "{:?}", g.unit_training_options(u));
    }
}
