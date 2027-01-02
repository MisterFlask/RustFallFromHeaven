//! Formation battles (phase 6, revision 4: the owner's Ogre Battle-style engagements; the browser
//! prototype's `run()` made integer and exact): the pure resolver, which knows nothing of `Game`.
//! docs/ENGAGEMENTS.md has the rules in full; in short:
//!
//! **The field.** Each side stands on a grid of 3 rows (front 0, middle 1, rear 2) by its lanes
//! ([`lanes_for`] its slots). A [`Fighter`] holds one cell, a large one two cells side by side in
//! one row (lanes `l` and `l + 1`), and is the front or back unit of both its lanes.
//!
//! **Order.** A battle is `rounds` rounds (the game's one). In each, pass k
//! (from 1 to the most actions any unit has from its row at the round's start) lets every unit on
//! the field with at least k actions from its current row act once. Within a pass the faster act
//! first (speed: the unit's, plus `first_strike_speed` per first strike and per chance first
//! strike rolled at the battle's start, less `wading_speed` for an attacker's unit wading a river);
//! equal speeds by a coin each mover draws at the pass's start. Before the first round (round 0)
//! every caster that knows a charm or hex casts its first, at no action, and every fighter with an
//! innate spell ([`Innate`]: it knows a battle spell but has no SPELL action) casts it once. One unit acts at a time
//! and each hit lands at once: a unit killed (or withdrawn, or knocked back to a row with fewer
//! actions) before its turn in a pass does not act in it. The battle ends after the last round,
//! or at once when a side has no unit left on the field.
//!
//! **An action** ([`ActionKind`]): its reach (who it can hit), its target among them
//! ([`Formation::choose`]: a flanker's anti-flank units first, then nearby first, the units within
//! one lane of the hitter, but for a charge where flanking works; then the kill or the most hurt),
//! a miss roll for physical kinds, a crit roll for the single-target
//! physical kinds, the hit (`max(1, expected x r)`, r drawn in `rand_min..=rand_max` percent, a
//! crit `crit_damage_pct` of it), a splash on the target's neighbours for units with collateral
//! damage (stronger with Barrage, weaker on a unit with Drill's protection) and spells that
//! splash, and a knock-back for a melee crit. A heal restores
//! `base_damage x heal_pct x r` to the most hurt ally. The expected damage of a hit
//! ([`Formation::expected`]) is `base_damage x 100 x A / (A + Dv)` centi-HP, then times its
//! percentages (a spell's power, the ground's, the first round's charge, the hitter's for the
//! round and the pass, a splash's) over one division.
//!
//! **Withdrawal** replaces a killing hit: a unit with a withdrawal chance that a hit would kill
//! rolls it, and on a success the hit does nothing and the unit leaves the battle alive (never a
//! defender in a city). **Siege**: a unit with a combat limit below 100 never takes a target below
//! `(100 - limit)%` of its max HP, and such targets are not in its reach; a splash never takes a
//! unit below its splasher's collateral limit either.
//!
//! **Bodyguard** ([`Fighter::bodyguard`]): once per battle it takes a hit that would kill the
//! ally behind it, the damage worked out against itself with the hit's own r ([`Run::bodyguard`]); no withdrawal is
//! rolled for the ally. It draws nothing.
//!
//! **RNG** ([`BattleRng`], the game's sync RNG in a real fight), in this order and nowhere else:
//! per battle, each fighter with chance first strikes in fighter order ("Engagement first
//! strikes", `0..=chance`); per pass, each mover in fighter order ("Engagement order", the coin,
//! `0..COIN`); per action, a Wonder's outcome ("Engagement wonder", `0..` its weights), a physical
//! one's miss ("Engagement miss", `0..100`), if it lands a crit
//! roll for strike, charge, stab and shoot ("Engagement crit"), then r ("Engagement hit"), the
//! target's withdrawal if the hit would kill it ("Engagement withdraw"), then for each splashed
//! neighbour in (lane, row) order its r and its withdrawal; a heal draws its r ("Engagement heal").
//! An action with no target in reach, a heal with no one hurt and a neighbour not splashed (at its
//! floor, or fully protected from collateral damage) draw nothing.
//!
//! Integers throughout: HP in centi-HP, A and Dv x100, percentages multiplied in `i128` and
//! divided once. No map iteration, every sort a total order (ties by fighter index last).

pub mod training;
use training::Archetype as A;
pub mod types;
pub use types::{
    rows_best_row, rows_kind, rows_with_battle_spell, rows_with_extra_actions, ActionKind, AttackPattern, BattleCharm, Presence, RowActions, ROWS, ROW_TOKENS,
};

pub mod arms_cards;
mod magic;
pub mod more_cards;
pub mod spawn;
#[cfg(test)]
mod magic_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod rng {
    use super::BattleRng;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Rng(u32);
    impl Rng {
        pub fn new(seed: u32) -> Rng {
            Rng(seed)
        }
        pub fn get_i(&mut self, num: i32, _log: &str) -> i32 {
            self.0 = 1103515245u32.wrapping_mul(self.0).wrapping_add(12345);
            ((((self.0 >> 16) & 0xFFFF) * (num as u16) as u32) / 65536) as i32
        }
    }
    impl BattleRng for Rng {
        fn rand(&mut self, n: i32, label: &'static str) -> i32 {
            self.get_i(n, label)
        }
    }
}
#[cfg(test)]
use rng::Rng;

pub use magic::{add_illusions, Applied, Bare, FighterMagic, IllusionSpell, MagicState};

/// Which side a fighter is on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Attacker,
    Defender,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Attacker => Side::Defender,
            Side::Defender => Side::Attacker,
        }
    }

    /// 0 for the attacker, 1 for the defender.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// The synchronized RNG, as the resolvers draw from it. The rules back it with the game's
/// RNG; tests and previews use a seeded RNG.
pub trait BattleRng {
    /// A draw in `0..n` (`1 <= n <= 65535`); `label` names it.
    fn rand(&mut self, n: i32, label: &'static str) -> i32;
}

/// A fighter's index in [`Formation::fighters`].
pub type FighterIdx = u16;

/// The sides of a coin drawn for the order of equal speeds: CvRandom's largest range (the
/// prototype's `2^20` does not fit its `u16`). Equal coins keep fighter order.
pub const COIN: i32 = 0xFFFF;

/// No chance (miss, crit) goes above this, in percent.
pub const MAX_CHANCE: i32 = 95;

/// The lanes of a side with `slots` slots: `max(2, ceil((slots + 2) / 3))`.
pub fn lanes_for(slots: i32) -> u8 {
    ((slots + 2 + 2) / 3).clamp(2, u8::MAX as i32) as u8
}

/// The per-pair strengths (`Game::engage_hit`): the hitter's A against this target and the
/// target's Dv against this hitter, both x100; for its SPELL actions, its magic and the target's
/// magic defence, x100, and the percentage of the spell's damage the target takes (100 less its
/// resistance to the spell's damage type); and the percentage of every hit's damage for the pair
/// (`pct`: the hitter's damage against the target's unit combat, size or walls, less the
/// target's resistance to the hitter's unit combat; docs/UNIT_ROLES.md).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Pair {
    pub a: i32,
    pub dv: i32,
    pub ma: i32,
    pub md: i32,
    pub spell_pct: i32,
    pub pct: i32,
}

impl Pair {
    /// A pair whose magic is its A and Dv, the spell's damage whole, no type modifier.
    pub fn physical(a: i32, dv: i32) -> Pair {
        Pair { a, dv, ma: a, md: dv, spell_pct: 100, pct: 100 }
    }
}

/// The defended plot's ground, as the battle reads it (docs/ENGAGEMENTS.md, "The ground").
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ground {
    /// A city: the attacker's arrows fly short; its defenders never withdraw; no flanking.
    pub city: bool,
    /// A forest or jungle: arrows and stones fly short on both sides; no flanking.
    pub forest: bool,
    /// Hills: the attacker's hits are weaker, the defender's arrows and stones stronger; the
    /// attacker charges uphill (no first-round bonus).
    pub hills: bool,
    /// Open ground (a flat plot of an open terrain without a forest or jungle): large units hit
    /// harder.
    pub open: bool,
    /// A marsh: no flanking; large units hit softer.
    pub marsh: bool,
    /// The attacker crosses a river: its units that do not cross rivers freely act slower for the
    /// battle (wading).
    pub crossing: bool,
    /// Card: the Trench (`engagement_attacker_first_round_percent`): the attacker's hits in round
    /// 1 deal this percent (0: no trench).
    pub trench_pct: i32,
}

impl Ground {
    /// Whether flanking works here (no city, no forest or jungle): a charge reaches anyone and
    /// is harder in the first round.
    pub fn flanking(&self) -> bool {
        !self.city && !self.forest && !self.marsh
    }

    /// The ground's rules that apply here, in the order [`GroundRule`] lists them (the battle
    /// log's and the plan's words).
    pub fn rules(&self, p: &Params) -> Vec<GroundRule> {
        let mut out = Vec::new();
        if self.city {
            out.push(GroundRule::CityShots { pct: p.city_attacker_shot_pct });
        }
        if self.forest {
            out.push(GroundRule::ForestRanged { pct: p.forest_ranged_pct });
        }
        if self.hills {
            out.push(GroundRule::HillsAttacker { pct: p.hills_attacker_pct });
            out.push(GroundRule::HillsDefenderRanged { pct: p.hills_defender_ranged_pct });
        }
        if self.forest {
            out.push(GroundRule::ForestStab { pct: p.forest_stab_pct });
        }
        if self.open {
            out.push(GroundRule::LargeDealt { pct: p.open_large_pct });
        } else if self.forest || self.marsh {
            out.push(GroundRule::LargeDealt { pct: p.rough_large_pct });
        }
        if self.crossing {
            out.push(GroundRule::Wading { speed: p.wading_speed });
        }
        if self.trench_pct != 0 {
            out.push(GroundRule::Trench { pct: self.trench_pct });
        }
        if !self.flanking() {
            out.push(GroundRule::NoFlanking);
        } else if self.hills {
            out.push(GroundRule::Uphill { pct: 100 + p.charge_bonus });
        } else {
            out.push(GroundRule::Charge { pct: 100 + p.charge_bonus });
        }
        out
    }
}

/// A rule of the ground that applies to a battle ([`Ground::rules`]; percentages of a hit).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum GroundRule {
    /// A city: the attacker's SHOOT deals `pct`.
    CityShots { pct: i32 },
    /// A forest or jungle: SHOOT and BOMBARD deal `pct` on both sides.
    ForestRanged { pct: i32 },
    /// Hills: every hit of the attacker deals `pct`.
    HillsAttacker { pct: i32 },
    /// Hills: the defender's SHOOT and BOMBARD deal `pct`.
    HillsDefenderRanged { pct: i32 },
    /// Flanking works: a charge reaches anyone, and its first-round hits deal `pct`.
    Charge { pct: i32 },
    /// No flanking (a city, a forest or jungle, a marsh): a charge is a strike.
    NoFlanking,
    /// A forest or jungle: STAB deals `pct` on both sides.
    ForestStab { pct: i32 },
    /// A large unit's hits deal `pct` (open ground more, a forest, jungle or marsh less).
    LargeDealt { pct: i32 },
    /// Across a river: the attacker's units that do not cross rivers freely act at `speed` less for
    /// the battle (never below 0). It changes no hit's damage.
    Wading { speed: i32 },
    /// The Trench: the attacker's hits deal `pct` in round 1.
    Trench { pct: i32 },
    /// Hills: flanking works, but only the defender's charges get the first-round bonus (`pct`):
    /// the attacker charges uphill.
    Uphill { pct: i32 },
}

/// Which units a [`GroundRule`] changes the hits of ([`RuleReach::units`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RuleUnits {
    All,
    /// Large units only.
    Large,
    /// Units that do not cross rivers freely (`bRiver`).
    NotRiver,
}

/// Which hits a [`GroundRule`] changes ([`GroundRule::reach`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RuleReach {
    /// The side whose hits it changes; `None`: both sides'.
    pub side: Option<Side>,
    /// The action kinds whose hits it changes; `None`: every kind.
    pub kinds: Option<&'static [ActionKind]>,
    /// It changes the hits of the first round only.
    pub first_round: bool,
    /// Whose hits among the side's units.
    pub units: RuleUnits,
}

impl RuleReach {
    /// Whether the rule changes a hit of `kind` by side `side` in round `round` (from 1).
    pub fn touches(&self, side: Side, kind: ActionKind, round: i32) -> bool {
        (!self.first_round || round == 1)
            && self.side.is_none_or(|s| s == side)
            && self.kinds.is_none_or(|ks| ks.contains(&kind))
    }
}

impl GroundRule {
    /// The rule's percentage of a hit it changes (`None`: no flanking and wading, which change no
    /// hit's damage).
    pub fn pct(&self) -> Option<i32> {
        match *self {
            GroundRule::CityShots { pct }
            | GroundRule::ForestRanged { pct }
            | GroundRule::HillsAttacker { pct }
            | GroundRule::HillsDefenderRanged { pct }
            | GroundRule::Charge { pct }
            | GroundRule::ForestStab { pct }
            | GroundRule::LargeDealt { pct }
            | GroundRule::Trench { pct }
            | GroundRule::Uphill { pct } => Some(pct),
            GroundRule::NoFlanking | GroundRule::Wading { .. } => None,
        }
    }

    /// Which hits (for wading: which units' speed) the rule changes: the side, the action kinds,
    /// the first round only. The
    /// resolver applies the rules in `Formation::ground_pcts` and `Formation::expected_power` (a
    /// test checks the two agree for every rule); the host serves it with each rule, so the
    /// screens do not hold their own table.
    pub fn reach(&self) -> RuleReach {
        use ActionKind as K;
        const RANGED: &[ActionKind] = &[K::Shoot, K::Bombard];
        let (side, kinds, first_round): (Option<Side>, Option<&'static [ActionKind]>, bool) = match self {
            GroundRule::CityShots { .. } => (Some(Side::Attacker), Some(&[K::Shoot]), false),
            GroundRule::ForestRanged { .. } => (None, Some(RANGED), false),
            GroundRule::HillsAttacker { .. } => (Some(Side::Attacker), None, false),
            GroundRule::HillsDefenderRanged { .. } => (Some(Side::Defender), Some(RANGED), false),
            GroundRule::Charge { .. } => (None, Some(&[K::Charge]), true),
            GroundRule::NoFlanking => (None, Some(&[]), false),
            GroundRule::ForestStab { .. } => (None, Some(&[K::Stab]), false),
            GroundRule::LargeDealt { .. } => (None, None, false),
            GroundRule::Wading { .. } => (Some(Side::Attacker), None, false),
            GroundRule::Trench { .. } => (Some(Side::Attacker), None, true),
            GroundRule::Uphill { .. } => (Some(Side::Defender), Some(&[K::Charge]), true),
        };
        let units = match self {
            GroundRule::LargeDealt { .. } => RuleUnits::Large,
            GroundRule::Wading { .. } => RuleUnits::NotRiver,
            _ => RuleUnits::All,
        };
        RuleReach { side, kinds, first_round, units }
    }
}

/// The rule constants a battle reads (the `ENGAGEMENT_*` defines; percentages in percent).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Params {
    /// B in the expected damage `B x A / (A + Dv)`, in HP.
    pub base_damage: i32,
    /// r, in percent: `rand_min..=rand_max`.
    pub rand_min: i32,
    pub rand_max: i32,
    pub rounds: i32,
    /// Speed per first strike (and per chance first strike rolled).
    pub first_strike_speed: i32,
    /// The miss chance of a physical action, and what a shot and a bombardment add to it.
    pub shoot_miss_pct: i32,
    pub bombard_miss_pct: i32,
    /// A crit's damage, in percent of the hit.
    pub crit_damage_pct: i32,
    /// What a charge adds in the first round where flanking works.
    pub charge_bonus: i32,
    /// A splash on each neighbour, in percent of the hit on the target.
    pub splash_pct: i32,
    /// The magic bolt's power (a caster that knows no damage spell).
    pub bolt_pct: i32,
    /// A heal: `base_damage x heal_pct x r` (a fighter's own `heal_pct` takes its place).
    pub heal_pct: i32,
    /// The attack patterns' extra hits, in percent of a hit on the target (AttackPattern).
    pub volley_pct: i32,
    pub pierce_pct: i32,
    pub sweep_pct: i32,
    pub cleave_pct: i32,
    pub trample_pct: i32,
    /// A missile's strike ([`missile_hit`]), in percent of a hit.
    pub missile_pct: i32,
    /// A ship's shot into a battle on the coast ([`shore_shot`]), in percent of a SHOOT hit.
    pub shore_pct: i32,
    pub city_attacker_shot_pct: i32,
    pub forest_ranged_pct: i32,
    pub hills_attacker_pct: i32,
    pub hills_defender_ranged_pct: i32,
    /// The ground's lines (docs/ENGAGEMENTS.md, "The ground"): STAB in a forest or jungle; a
    /// large unit's hits on open ground and in a forest, jungle or marsh.
    pub forest_stab_pct: i32,
    pub open_large_pct: i32,
    pub rough_large_pct: i32,
    /// Wading: the speed the attacker's units that do not cross rivers freely lose when it
    /// crosses a river (never below 0).
    pub wading_speed: i32,
}

impl Default for Params {
    /// The spec's values (revision 4; two rounds, as `ENGAGEMENT_ROUNDS` was from 2026-11-21 to
    /// 2026-11-29). The game reads its own from the defines.
    fn default() -> Params {
        Params {
            base_damage: 40,
            rand_min: 80,
            rand_max: 120,
            rounds: 2,
            first_strike_speed: 2,
            shoot_miss_pct: 10,
            bombard_miss_pct: 15,
            crit_damage_pct: 150,
            charge_bonus: 100,
            splash_pct: 50,
            bolt_pct: 60,
            heal_pct: 50,
            volley_pct: 50,
            pierce_pct: 50,
            sweep_pct: 35,
            cleave_pct: 60,
            trample_pct: 60,
            missile_pct: 50,
            shore_pct: 100,
            city_attacker_shot_pct: 50,
            forest_ranged_pct: 50,
            hills_attacker_pct: 75,
            hills_defender_ranged_pct: 125,
            forest_stab_pct: 150,
            open_large_pct: 120,
            rough_large_pct: 75,
            wading_speed: 6,
        }
    }
}

impl Params {
    /// The percentage of a pattern's extra hits (`None` for a single target).
    pub fn pattern_pct(&self, pattern: AttackPattern) -> Option<i32> {
        match pattern {
            AttackPattern::Single => None,
            AttackPattern::Volley => Some(self.volley_pct),
            AttackPattern::Pierce => Some(self.pierce_pct),
            AttackPattern::Sweep => Some(self.sweep_pct),
            AttackPattern::Cleave => Some(self.cleave_pct),
            AttackPattern::Trample => Some(self.trample_pct),
        }
    }
}

/// What a caster casts with its SPELL actions.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spell {
    /// The damage spell (the caller's id: the rules pass the `SpellType` index), or `None`: the
    /// magic bolt.
    pub id: Option<u32>,
    /// Power, in percent of a hit.
    pub power: i32,
    /// It also hits the target's neighbours for `splash_pct` of a hit on it.
    pub splash: bool,
    /// Its own attack pattern (`battle_pattern`), in place of the splash and the row's pattern.
    pub pattern: Option<AttackPattern>,
    /// The caster's magic for this spell, x100, in place of the pair's ([`Pair::ma`]): an innate
    /// cast's ([`Innate`]); `None`: the pair's.
    pub magic: Option<i32>,
}

impl Spell {
    /// A damage spell the caster knows: power 100, with a splash.
    pub fn known(id: u32) -> Spell {
        Spell { id: Some(id), power: 100, splash: true, pattern: None, magic: None }
    }

    /// A damage spell of `power` with its own `pattern` (`None`: a splash).
    pub fn battle(id: u32, power: i32, pattern: Option<AttackPattern>) -> Spell {
        Spell { id: Some(id), power, splash: pattern.is_none(), pattern, magic: None }
    }

    /// The magic bolt: `bolt_pct`, one target (or its row's pattern).
    pub fn bolt(p: &Params) -> Spell {
        Spell { id: None, power: p.bolt_pct, splash: false, pattern: None, magic: None }
    }

    /// This spell cast at `magic` (x100) in place of the pair's magic.
    pub fn at_magic(self, magic: i32) -> Spell {
        Spell { magic: Some(magic), ..self }
    }
}

/// A fighter's innate spell (docs/ENGAGEMENTS.md, "Battle spells"): it knows a battle spell but has
/// no SPELL action, so it casts this one once as the battle opens (round 0), at no action. A charm
/// or hex is cast with the casters' charms; a damage spell (at its own magic: [`Spell::magic`]) and
/// a heal with the opening casts. It never becomes a caster: its rows are its own.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Innate {
    Charm(u32, BattleCharm),
    /// A damage spell; a Wonder's (`Spell::known`) rolls its outcome from the fighter's
    /// [`Fighter::wonder`].
    Damage(Spell),
    /// A heal: on the most hurt ally; nothing (no event) when no ally is hurt.
    Heal(HealSpell),
}

/// One outcome of a Wonder's die roll (`battle_wonder`): a damage spell, a heal or a charm or hex,
/// cast as the caster's own would be.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WonderOutcome {
    Damage(Spell),
    Heal(HealSpell),
    Charm(u32, BattleCharm),
}

/// A heal spell (`battle_heal`): cast with a spell action in place of the damage spell when an ally
/// is hurt by at least half of the heal.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HealSpell {
    pub id: u32,
    /// The heal, in percent of a hit.
    pub pct: i32,
    pub pattern: AttackPattern,
}

/// One unit on its side's grid, as the resolver sees it (the rules map units onto it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub side: Side,
    /// The caller's handle (the rules: the unit id), carried to the log untouched.
    pub tag: u32,
    pub skills: training::Skills,
    pub lane: u8,
    /// 0 front, 1 middle, 2 rear.
    pub row: u8,
    /// Two cells side by side (`lane` and `lane + 1`).
    pub large: bool,
    /// It crosses rivers freely (`bRiver`): no wading.
    pub river: bool,
    /// Maximum HP (100% of the damage field).
    pub max_hp: i32,
    /// HP at the start of the battle, in centi-HP; 1..=`max_hp * 100`.
    pub hp: i32,
    /// Its speed before first strikes, which the resolver adds (the rules pass
    /// `Game::unit_engage_speed`: its type's own, else its role's).
    pub speed: i32,
    pub first_strikes: i32,
    /// Rolled at the battle's start: `0..=chance` more first strikes.
    pub chance_first_strikes: i32,
    /// What it does from each row, with a tier 4 unit's or a hero's extra action
    /// (`Game::unit_engage_actions`: its type's own rows, else its role's).
    pub actions: [RowActions; ROWS],
    /// Its A against nobody in particular, x100: the kill choice's "most dangerous", the ties and
    /// a charge's threat.
    pub a: i32,
    /// Its accuracy: its chance to hit with a physical action, before the target's evasion
    /// (`Game::unit_engage_accuracy`).
    pub accuracy: i32,
    /// Its evasion: taken off a physical hitter's chance to hit it (`Game::unit_engage_evasion`).
    pub evasion: i32,
    /// Its crit chance (`Game::unit_engage_crit`).
    pub crit: i32,
    /// Of an anti-flank role: enemy flankers take it first.
    pub anti_flank: bool,
    /// A flanker (its rows charge: `Game::unit_engage_flanks`): it takes anti-flank units in its
    /// reach first.
    pub flanker: bool,
    /// Withdrawal chance in percent (a defender in a city never withdraws, whatever this says).
    pub withdraw_pct: i32,
    /// Combat limit in percent of max HP (100: none).
    pub combat_limit: i32,
    /// Collateral damage: `Some(limit)` splashes its damaging hits on the target's neighbours,
    /// never taking one past `limit`% damage (FfH's `iCollateralDamageLimit`).
    pub collateral_limit: Option<i32>,
    /// What its collateral splash adds, in percent (Barrage's `iCollateralDamageChange`: FfH's
    /// `getExtraCollateralDamage`).
    pub collateral_extra: i32,
    /// How much less collateral splash it takes, in percent (Drill's
    /// `iCollateralDamageProtection`); at 100 or more it is never splashed by collateral damage.
    pub collateral_protection: i32,
    /// What its SPELL actions cast.
    pub spell: Spell,
    /// Its heal spell, cast in place of `spell` when an ally is hurt enough.
    pub heal_spell: Option<HealSpell>,
    /// Its charms and hexes (the spell id and the effect), the highest tier first: it casts the
    /// first as the battle opens (round 0, at no action), lasting the battle (docs/ENGAGEMENTS.md,
    /// "Battle spells").
    pub charms: Vec<(u32, BattleCharm)>,
    /// A Wonder in place of its damage spell: each cast rolls one of these outcomes by weight.
    pub wonder: Vec<(i32, WonderOutcome)>,
    /// Its innate spell, cast once as the battle opens (a fighter without a SPELL action).
    pub innate: Option<Innate>,
    /// A Sentinel of the defended city (docs/SIEGES.md): never knocked back, never healed; it
    /// takes the shots and spells aimed past it in its lanes, and BOMBARD takes it first.
    pub fixed: bool,
    /// Its attack pattern from each row (docs/UNIT_ROLES.md).
    pub patterns: [AttackPattern; ROWS],
    /// Centi-HP taken off each physical hit on it (at least 1 centi-HP gets through), unless the
    /// hitter's `pierce`.
    pub armor: i32,
    pub pierce: bool,
    /// Fire damage (centi-HP) to every enemy in the front row when it falls (0: none).
    pub death_burst: i32,
    /// Its hits cannot be withdrawn from.
    pub pursuit: bool,
    /// Once per battle it takes a hit that would kill the ally behind it.
    pub bodyguard: bool,
    /// Its heal, in percent of a hit (`None`: the params').
    pub heal_pct: Option<i32>,
    /// This fighter cannot receive healing of any kind (Siege Hunger; an Automaton away from a Forge).
    pub healing_blocked: bool,
    /// Its hits' damage in rounds 1, 2 and 3 and later, in percent (the game sets
    /// `pass_pct`).
    pub round_pct: [i32; ROWS],
    /// Its hits' damage in a round's pass 1, pass 2 and pass 3 and later, in percent
    /// (`pass_percent`).
    pub pass_pct: [i32; ROWS],
    /// Its unit combat as a bit (0: none), and the unit combats it goes for first (a mask).
    pub class_bit: u64,
    pub prefer: u64,
    /// What the great-person cards give it in a battle (docs/CARDS.md; [`arms_cards`]).
    pub arms: arms_cards::Arms,
    /// Card: its battle magic (docs/CARDS.md; `magic.rs`).
    pub magic: FighterMagic,
    /// Card: its battle kit (docs/CARDS.md; [`more_cards`]).
    pub kit: more_cards::Kit,
    /// Units created on a kill (`spawn.rs`): its chance (percent, a roll of `0..100` at most this)
    /// that a kill of a [`Fighter::fodder`] enemy creates one; `None`: it creates none.
    pub spawn_chance: Option<i32>,
    /// A unit fighter `spawner`'s kills create: off the field until one does.
    pub spawner: Option<FighterIdx>,
    /// A kill of it can create a unit (it is alive, can be captured, is no equipment).
    pub fodder: bool,
}

impl Fighter {
    /// A frontline unit at full health in the front row of lane 0: speed 4, two strikes from the
    /// front, one from further back, A 400.
    pub fn new(side: Side, max_hp: i32) -> Fighter {
        let strike = |count| RowActions { kind: ActionKind::Strike, count };
        Fighter {
            side,
            tag: 0,
            skills: training::Skills::default(),
            lane: 0,
            row: 0,
            large: false,
            river: false,
            max_hp,
            hp: max_hp * 100,
            speed: 4,
            first_strikes: 0,
            chance_first_strikes: 0,
            actions: [strike(2), strike(1), strike(1)],
            a: 400,
            accuracy: 90,
            evasion: 0,
            crit: 10,
            anti_flank: false,
            flanker: false,
            withdraw_pct: 0,
            combat_limit: 100,
            collateral_limit: None,
            collateral_extra: 0,
            collateral_protection: 0,
            spell: Spell { id: None, power: 60, splash: false, pattern: None, magic: None },
            heal_spell: None,
            charms: Vec::new(),
            wonder: Vec::new(),
            innate: None,
            fixed: false,
            patterns: [AttackPattern::Single; ROWS],
            armor: 0,
            pierce: false,
            death_burst: 0,
            pursuit: false,
            bodyguard: false,
            heal_pct: None,
            healing_blocked: false,
            round_pct: [100; ROWS],
            pass_pct: [100; ROWS],
            class_bit: 0,
            prefer: 0,
            arms: arms_cards::Arms::default(),
            magic: FighterMagic::default(),
            kit: more_cards::Kit::default(),
            spawn_chance: None,
            spawner: None,
            fodder: false,
        }
    }

    /// The lanes it stands in.
    pub fn lanes(&self) -> std::ops::RangeInclusive<u8> {
        self.lane..=self.lane + self.large as u8
    }

    /// The slots it fills (a large unit two).
    pub fn slots(&self) -> i32 {
        1 + self.large as i32
    }
}

/// A value times percentages, divided once at the end.
struct Pcts {
    num: i128,
    den: i128,
}

impl Pcts {
    fn mul(&mut self, pct: i32) {
        self.num *= pct.max(0) as i128;
        self.den *= 100;
    }
}

/// What a hit is to its action: its target, a neighbour splashed (collateral damage, a spell's
/// splash) or an attack pattern's extra hit at its percentage.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Extra {
    Target,
    Splash,
    Pattern(i32),
}

/// The battle: its rules, ground, each side's lanes, the fighters and the pair table.
#[derive(Clone, Debug)]
pub struct Formation {
    pub params: Params,
    pub ground: Ground,
    /// Lanes per side (attacker, defender).
    pub lanes: [u8; 2],
    pub fighters: Vec<Fighter>,
    /// `n * n`, `[h * n + t]`: the pair table as given (cross-side entries only).
    pairs: Vec<Pair>,
}

/// A formation the resolver cannot play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormationError {
    /// A fighter outside its side's lanes or rows (or a large one at the last lane).
    OffGrid(FighterIdx),
    /// Two fighters of a side in one cell.
    Overlap(FighterIdx, FighterIdx),
}

impl Formation {
    /// A battle of `fighters` on `ground`, `lanes` per side, `pair(h, t)` giving the hitter's A
    /// and the target's Dv for every cross-side pair. Fighters' HP is clamped to
    /// 1..=`max_hp * 100`, `max_hp` to at least 1.
    pub fn new(params: Params, ground: Ground, lanes: [u8; 2], mut fighters: Vec<Fighter>, mut pair: impl FnMut(usize, usize) -> Pair) -> Formation {
        assert!(fighters.len() <= FighterIdx::MAX as usize, "too many fighters");
        for f in fighters.iter_mut() {
            f.max_hp = f.max_hp.max(1);
            f.hp = f.hp.clamp(1, f.max_hp * 100);
        }
        let n = fighters.len();
        let mut pairs = vec![Pair::default(); n * n];
        for h in 0..n {
            for t in 0..n {
                // Card: same-side pairs too, for a fighter that hits its own side (madness).
                if h != t {
                    pairs[h * n + t] = pair(h, t);
                }
            }
        }
        Formation { params, ground, lanes, fighters, pairs }
    }

    /// Every fighter inside its side's grid, one per cell.
    pub fn validate(&self) -> Result<(), FormationError> {
        for (i, f) in self.fighters.iter().enumerate() {
            let lanes = self.lanes[f.side.index()];
            if f.row as usize >= ROWS || *f.lanes().end() >= lanes {
                return Err(FormationError::OffGrid(i as FighterIdx));
            }
            for (j, g) in self.fighters.iter().enumerate().take(i) {
                if g.side == f.side && g.row == f.row && f.lanes().any(|l| g.lanes().contains(&l)) {
                    return Err(FormationError::Overlap(j as FighterIdx, i as FighterIdx));
                }
            }
        }
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.fighters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fighters.is_empty()
    }

    /// The hitter's A and the target's Dv, magic and magic defence for this pair (x100, >= 1).
    pub fn pair(&self, h: usize, t: usize) -> Pair {
        let p = self.pairs[h * self.fighters.len() + t];
        Pair { a: p.a.max(1), dv: p.dv.max(1), ma: p.ma.max(1), md: p.md.max(1), spell_pct: p.spell_pct.max(0), pct: p.pct.max(0) }
    }

    /// The ground's percentages on a hit of `kind` by `h` on `t`, multiplied into `x` (several
    /// multiply).
    fn ground_pcts(&self, h: usize, t: usize, kind: ActionKind, x: &mut Pcts) {
        let (p, g) = (&self.params, &self.ground);
        let attacker = self.fighters[h].side == Side::Attacker;
        let shot_or_stone = matches!(kind, ActionKind::Shoot | ActionKind::Bombard);
        // Card: arrows at the walls strike a Sentinel as a stone does (more_cards.rs).
        if g.city && attacker && self.kit_city_shot(h, t, kind) {
            x.mul(p.city_attacker_shot_pct);
        }
        if g.forest && shot_or_stone {
            x.mul(p.forest_ranged_pct);
        }
        if g.hills && attacker {
            x.mul(p.hills_attacker_pct);
        }
        if g.hills && !attacker && shot_or_stone {
            x.mul(p.hills_defender_ranged_pct);
        }
        if g.forest && kind == ActionKind::Stab {
            x.mul(p.forest_stab_pct);
        }
        if self.fighters[h].large {
            if g.open {
                x.mul(p.open_large_pct);
            } else if g.forest || g.marsh {
                x.mul(p.rough_large_pct);
            }
        }
    }

    /// The ground's first-round percentage on a hit by `h` in round `round` (the Trench),
    /// multiplied into `x`.
    fn ground_round_pcts(&self, h: usize, round: i32, x: &mut Pcts) {
        if round != 1 || self.fighters[h].side != Side::Attacker {
            return;
        }
        if self.ground.trench_pct != 0 {
            x.mul(self.ground.trench_pct);
        }
    }

    /// The expected damage of a hit of `kind` (as it is fought: a charge where flanking does not
    /// work is a strike) by `h` on `t` in round `round` (its first pass), in centi-HP: `base_damage x 100 x A /
    /// (A + Dv)`, then times the spell's power, the ground's percentages, the first round's
    /// charge bonus and (`splash`) the splash percentage, for a collateral splash also times
    /// `100 + h`'s collateral extra and `100 - t`'s collateral protection, divided once.
    pub fn expected(&self, h: usize, t: usize, kind: ActionKind, round: i32, splash: bool) -> i32 {
        self.expected_with(h, t, kind, round, if splash { Extra::Splash } else { Extra::Target })
    }

    /// [`Formation::expected`] for a hit of any [`Extra`]: also times the pair's percentage
    /// ([`Pair::pct`]) and `h`'s percentage for the round; a pattern's extra hit times its
    /// percentage (no collateral terms).
    pub fn expected_with(&self, h: usize, t: usize, kind: ActionKind, round: i32, extra: Extra) -> i32 {
        self.expected_power(h, t, kind, round, extra, self.fighters[h].spell.power)
    }

    /// [`Formation::expected_with`] for a spell of `power` (a Wonder's outcome).
    pub fn expected_power(&self, h: usize, t: usize, kind: ActionKind, round: i32, extra: Extra, power: i32) -> i32 {
        self.expected_at(h, t, kind, round, 1, extra, power)
    }

    /// [`Formation::expected_power`] in pass `pass` of round `round` (pass 0, before the passes:
    /// the opening casts, as pass 1): also times `h`'s percentage for the pass ([`Fighter::pass_pct`]).
    #[allow(clippy::too_many_arguments)]
    pub fn expected_at(&self, h: usize, t: usize, kind: ActionKind, round: i32, pass: i32, extra: Extra, power: i32) -> i32 {
        self.expected_magic(h, t, kind, round, pass, extra, power, None)
    }

    /// [`Formation::expected_at`] for a spell cast at `magic` (x100) in place of the pair's magic
    /// (an innate cast: [`Spell::magic`]); `None`: the pair's.
    #[allow(clippy::too_many_arguments)]
    pub fn expected_magic(&self, h: usize, t: usize, kind: ActionKind, round: i32, pass: i32, extra: Extra, power: i32, magic: Option<i32>) -> i32 {
        let splash = extra == Extra::Splash;
        let p = self.pair(h, t);
        let ma = magic.map_or(p.ma, |m| m.max(1));
        // A spell is the caster's magic against the target's magic defence (docs/UNIT_STATS.md).
        let (a, dv) = if kind == ActionKind::Spell { (ma as i64, p.md as i64) } else { (p.a as i64, p.dv as i64) };
        let mean = mean_damage(self.params.base_damage, a, dv);
        let mut x = Pcts { num: mean as i128, den: 1 };
        if kind == ActionKind::Spell {
            x.mul(power);
            x.mul(p.spell_pct);
        }
        self.ground_pcts(h, t, kind, &mut x);
        self.ground_round_pcts(h, round, &mut x);
        // Card: a charge that reaches anywhere (more_cards.rs). No bonus charging uphill.
        if kind == ActionKind::Charge && round == 1 && self.flanks(h) && !(self.ground.hills && self.fighters[h].side == Side::Attacker) {
            x.mul(100 + self.params.charge_bonus);
        }
        x.mul(p.pct);
        self.arms_taken(t, kind, &mut x);
        // Card: a shield bearer (more_cards.rs).
        self.kit_taken(t, kind, &mut x);
        x.mul(self.fighters[h].round_pct[(round.max(1) as usize - 1).min(ROWS - 1)]);
        x.mul(self.fighters[h].pass_pct[(pass.max(1) as usize - 1).min(ROWS - 1)]);
        if let Extra::Pattern(pct) = extra {
            x.mul(pct);
        }
        if splash {
            x.mul(self.params.splash_pct);
            if self.collateral_splash(h, kind) {
                x.mul(100 + self.fighters[h].collateral_extra);
                x.mul(100 - self.fighters[t].collateral_protection);
            }
        }
        (x.num / x.den).min(i32::MAX as i128) as i32
    }

    /// The expected damage of a missile's strike by `h` on `t` ([`missile_hit`]), in centi-HP:
    /// `base_damage x 100 x A / (A + Dv)` times `missile_pct`. The ground's percentages do not
    /// apply: it strikes from outside the field (the rules put the plot's own defence in its
    /// target's Dv instead, as before formation battles).
    pub fn missile_expected(&self, h: usize, t: usize) -> i32 {
        let p = self.pair(h, t);
        let (a, dv) = (p.a as i64, p.dv as i64);
        let mean = mean_damage(self.params.base_damage, a, dv);
        let mut x = Pcts { num: mean as i128, den: 1 };
        x.mul(self.params.missile_pct);
        x.mul(p.pct);
        (x.num / x.den).min(i32::MAX as i128) as i32
    }

    /// Whether `h`'s hits of `kind` splash as collateral damage: it has collateral damage, and
    /// the hit is not a known spell's (which splashes as the spell: no collateral limit, Barrage
    /// or protection).
    pub fn collateral_splash(&self, h: usize, kind: ActionKind) -> bool {
        let fh = &self.fighters[h];
        collateral_splashes(fh.collateral_limit.is_some(), kind, &fh.spell)
    }

    /// The HP (centi-HP) `h`'s hits never take `t` below: `(100 - limit)%` of its max HP for a
    /// hitter with a combat limit below 100, else 0.
    pub fn floor(&self, h: usize, t: usize) -> i32 {
        let limit = self.fighters[h].combat_limit;
        if limit < 100 {
            (100 - limit.clamp(0, 100)) * self.fighters[t].max_hp
        } else {
            0
        }
    }

    /// The HP (centi-HP) `h`'s collateral splash never takes `t` below: its combat limit's floor
    /// and its collateral limit's, the higher.
    pub fn splash_floor(&self, h: usize, t: usize) -> i32 {
        let collateral = self.fighters[h].collateral_limit.map_or(0, |limit| (100 - limit.clamp(0, 100)) * self.fighters[t].max_hp);
        self.floor(h, t).max(collateral)
    }

    /// The miss chance of a physical action of `kind` by `h` on `t`, in percent: 100 less its
    /// chance to hit, `h`'s accuracy less `t`'s evasion and what the kind takes off (SHOOT,
    /// BOMBARD), within `100 - MAX_CHANCE..=100` (docs/UNIT_STATS.md).
    pub fn miss_chance(&self, kind: ActionKind, h: usize, t: usize) -> i32 {
        100 - hit_chance(&self.params, kind, self.fighters[h].accuracy - self.fighters[t].evasion)
    }

    /// `h`'s crit chance on a strike, charge, stab or shoot, in percent (at most `MAX_CHANCE`).
    pub fn crit_chance(&self, h: usize) -> i32 {
        crit_chance_of(self.fighters[h].crit)
    }
}

/// The mean of a hit of `a` against `dv` (both x100), in centi-HP: `base_damage x 100 x A / (A +
/// Dv)`, before its percentages ([`Formation::expected_power`]). `a + dv` must not be 0.
pub fn mean_damage(base_damage: i32, a: i64, dv: i64) -> i64 {
    base_damage.max(0) as i64 * 100 * a / (a + dv)
}

/// The chance to hit of a physical action of `kind` whose hitter's accuracy less the target's
/// evasion is `accuracy`, in percent: less what the kind takes off (SHOOT, BOMBARD), within
/// `100 - MAX_CHANCE..=100` (docs/UNIT_STATS.md).
pub fn hit_chance(p: &Params, kind: ActionKind, accuracy: i32) -> i32 {
    let extra = match kind {
        ActionKind::Shoot => p.shoot_miss_pct,
        ActionKind::Bombard => p.bombard_miss_pct,
        _ => 0,
    };
    (accuracy - extra).clamp(100 - MAX_CHANCE, 100)
}

/// A crit chance of `crit` points, in percent: within `0..=MAX_CHANCE`.
pub fn crit_chance_of(crit: i32) -> i32 {
    crit.clamp(0, MAX_CHANCE)
}

/// Whether the hits of `kind` of a hitter that casts `spell` with its SPELL actions splash as
/// collateral damage: it has collateral damage (`collateral`), and the hit is not a known spell's
/// (which splashes as the spell: no collateral limit, Barrage or protection).
pub fn collateral_splashes(collateral: bool, kind: ActionKind, spell: &Spell) -> bool {
    collateral && !(kind == ActionKind::Spell && spell.splash)
}

/// Whom else an action hits besides its target ([`spread`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Spread {
    /// The pattern of its extra hits (SINGLE: none).
    pub pattern: AttackPattern,
    /// The extra hits' percentage: `Some` for a pattern other than SINGLE (none with a known
    /// spell's splash).
    pub pattern_pct: Option<i32>,
    /// A known spell's splash on the target's neighbours.
    pub spell_splash: bool,
    /// A collateral splash on the target's neighbours (no pattern takes its place).
    pub collateral: bool,
}

impl Spread {
    /// Its hits splash the target's neighbours (a spell's splash or a collateral one).
    pub fn splash(&self) -> bool {
        self.spell_splash || self.collateral
    }
}

/// What an action of `kind` hits besides its target: a SPELL casting `spell` takes the spell's
/// own pattern (none: its splash), else the row's (`row_pattern`, asked only then); a pattern's
/// extra hits take the place of a collateral splash (`collateral_splash`: the hitter's
/// [`collateral_splashes`]), a known spell's splash stays the spell's.
pub fn spread(p: &Params, kind: ActionKind, spell: &Spell, row_pattern: impl FnOnce() -> AttackPattern, collateral_splash: bool) -> Spread {
    let spell_splash = kind == ActionKind::Spell && spell.splash;
    let spell_pattern = if kind == ActionKind::Spell { spell.pattern } else { None };
    let pattern = spell_pattern.unwrap_or_else(row_pattern);
    let pattern_pct = if spell_splash { None } else { p.pattern_pct(pattern) };
    let collateral = pattern_pct.is_none() && collateral_splash;
    Spread { pattern, pattern_pct, spell_splash, collateral }
}

/// A battle's state as the resolver plays it.
#[derive(Clone, Debug)]
pub struct State {
    /// Centi-HP (0 for the dead).
    pub hp: Vec<i32>,
    /// The row each fighter acts from (knock-backs move it).
    pub row: Vec<u8>,
    pub alive: Vec<bool>,
    /// Left the battle alive (withdrew).
    pub gone: Vec<bool>,
    /// Speed after the battle's first strike rolls (and the charms and hexes on it).
    pub speed: Vec<i32>,
    /// The charms and hexes on each fighter: percent more damage dealt and taken, points of
    /// accuracy, evasion and crit.
    pub dmg_mod: Vec<i32>,
    pub taken_mod: Vec<i32>,
    pub acc_mod: Vec<i32>,
    pub eva_mod: Vec<i32>,
    pub crit_mod: Vec<i32>,
    /// Card: the battle magic's state (`magic.rs`).
    pub mx: MagicState,
}

impl State {
    /// The battle's start: every fighter on the field in its row with its HP and its speed
    /// before first strikes.
    pub fn new(f: &Formation) -> State {
        State {
            hp: f.fighters.iter().map(|x| x.hp).collect(),
            row: f.fighters.iter().map(|x| x.row).collect(),
            alive: vec![true; f.len()],
            gone: vec![false; f.len()],
            speed: f.fighters.iter().map(|x| x.speed).collect(),
            dmg_mod: vec![0; f.len()],
            taken_mod: vec![0; f.len()],
            acc_mod: vec![0; f.len()],
            eva_mod: vec![0; f.len()],
            crit_mod: vec![0; f.len()],
            mx: MagicState::new(f),
        }
    }

    /// Alive and not withdrawn (and, card: an illusion summoned).
    pub fn on_field(&self, i: usize) -> bool {
        self.alive[i] && !self.gone[i] && !self.mx.pending[i]
    }
}

/// Why an action did nothing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Note {
    /// No enemy in reach (or every one at the hitter's combat limit).
    NoTarget,
    /// A heal, and no ally is hurt.
    NoOneHurt,
    /// Held: its STRIKE, CHARGE or STAB was spent (a card: the Moat; [`arms_cards`]).
    Held,
    /// Card: the actor skips this action (the Lullaby).
    Skipped,
    Ignition,
    Bramblehide,
    Mutation,
    Recovery,
    Frostbite,
    /// A Skirmisher's hit took accuracy.
    Harassed,
    /// A Harpoonist's pull: the enemy takes more damage.
    Exposed,
    /// An Abductor's pull: the enemy skips its next action.
    Seized,
    /// Crazed: the attack went at the nearest unit of its own side.
    Wild,
    /// A fallen fighter's explosion ([`Fighter::death_burst`]).
    Burst,
}

/// Card: a fighter that enters the field with an event (an illusion summoned, a fighter revived):
/// its cell (its own lane) and HP (centi-HP).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub unit: FighterIdx,
    pub lane: u8,
    pub row: u8,
    pub hp: i32,
}

/// One hit of an action, on its target or (`splash`) a neighbour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub target: FighterIdx,
    /// The damage dealt, centi-HP: the HP it took (a killing hit: the HP the target had); 0 for a
    /// miss or a withdrawal.
    pub dmg: i32,
    /// The hit's expected damage (centi-HP, before r and a crit; 0 for a miss).
    pub expected: i32,
    /// r, in percent (0 for a miss).
    pub r: i32,
    pub crit: bool,
    pub miss: bool,
    pub killed: bool,
    pub withdrew: bool,
    pub splash: bool,
    /// The ally `target` took the hit for, as its bodyguard: the hit would have killed it.
    pub guarded: Option<FighterIdx>,
}

/// A heal: `amount` centi-HP restored to `target` (r in percent).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Heal {
    pub target: FighterIdx,
    pub amount: i32,
    pub r: i32,
}

/// A knock-back: `unit` moved from row `from` to `to`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Knock {
    pub unit: FighterIdx,
    /// A unit of the same footprint exchanging rows with the target in this action.
    pub swap: Option<FighterIdx>,
    pub from: u8,
    pub to: u8,
}

/// One action, in resolution order (the battle log's event; spec section 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Round and pass, both from 1.
    pub round: u8,
    pub pass: u8,
    pub actor: FighterIdx,
    /// The kind as fought (a charge where flanking does not work is a strike).
    pub kind: ActionKind,
    /// A spell's id ([`Spell::id`]; `None`: the magic bolt or not a spell).
    pub spell: Option<u32>,
    /// The target chosen (the centre of a splash, the ally healed).
    pub target: Option<FighterIdx>,
    /// The hits, the target's first, then the splash's in (lane, row) order.
    pub hits: Vec<Hit>,
    pub heal: Option<Heal>,
    pub knocked: Option<Knock>,
    pub note: Option<Note>,
    /// Card: the fighters that enter the field with it.
    pub entered: Vec<Entry>,
    /// A charm's or hex's: the fighters it landed on (empty for every other action).
    pub charmed: Vec<FighterIdx>,
}

/// What became of a fighter.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// On the field at the end.
    Standing,
    /// Killed by `by` in round `round`.
    Fell { by: FighterIdx, round: u8 },
    /// Left the battle alive in round `round` (its withdrawal took the place of a killing hit).
    Withdrew { round: u8 },
}

/// A kill, in kill order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Kill {
    pub victim: FighterIdx,
    pub killer: FighterIdx,
    pub round: u8,
}

/// A fighter at the end of the battle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct End {
    /// HP left, centi-HP (0: dead).
    pub hp: i32,
    /// The row it ended in.
    pub row: u8,
    /// Its speed in the battle and the chance first strikes it rolled.
    pub speed: i32,
    pub rolled_first_strikes: i32,
    pub fate: Fate,
    /// Damage it dealt and took (centi-HP; a killing hit counts the HP the victim had).
    pub dealt: i32,
    pub taken: i32,
    /// HP its heals restored, and HP it got back from heals (centi-HP).
    pub healed: i32,
    pub was_healed: i32,
}

/// The outcome of [`resolve`]: each fighter's end, the kills, the damage shares, whether each
/// side was cleared from the field, and (unless resolved quietly) the events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub fighters: Vec<End>,
    pub kills: Vec<Kill>,
    /// Rounds begun (0: a side had nobody at the start).
    pub rounds: u8,
    /// Per side (attacker, defender): no unit left on the field at the end.
    pub down: [bool; 2],
    /// Empty when resolved quietly.
    pub events: Vec<Event>,
    /// `n * n`: damage `h` dealt `t` (centi-HP; the shares for battle XP).
    dealt: Vec<i32>,
    /// The kills that created a unit (`spawn.rs`), in kill order.
    pub spawned: Vec<spawn::Spawned>,
}

impl Outcome {
    /// The damage `h` dealt `t` in the battle (centi-HP).
    pub fn dealt(&self, h: usize, t: usize) -> i32 {
        self.dealt[h * self.fighters.len() + t]
    }

    /// Fighters killed on each side (attacker, defender).
    pub fn losses(&self, f: &Formation) -> [usize; 2] {
        let mut l = [0; 2];
        for (x, e) in f.fighters.iter().zip(&self.fighters) {
            if matches!(e.fate, Fate::Fell { .. }) {
                l[x.side.index()] += 1;
            }
        }
        l
    }
}

/// Plays the battle on `rng`, with its events.
pub fn resolve(f: &Formation, rng: &mut impl BattleRng) -> Outcome {
    Run::new(f, true).run(rng)
}

/// [`resolve`] without the events (the same draws and the same outcome otherwise).
pub fn resolve_quiet(f: &Formation, rng: &mut impl BattleRng) -> Outcome {
    Run::new(f, false).run(rng)
}

/// A missile's strike (Q11: Fireball, Meteor): fighter `h` (alone on its side) hits one enemy
/// once, as a STRIKE from outside the field: the front unit of an enemy lane, by the normal
/// choice without nearby first, at its own strength ([`Formation::missile_expected`]: no ground
/// rules); no miss, no crit, no splash, no withdrawal; r drawn ("Engagement hit"), never below its
/// combat limit's floor. `None` (nothing drawn): no target in reach.
pub fn missile_hit(f: &Formation, h: usize, rng: &mut impl BattleRng) -> Option<Hit> {
    let s = State::new(f);
    let list = f.reach(&s, h, ActionKind::Strike);
    let t = f.choose_with(&s, h, ActionKind::Strike, 1, &list, true)?;
    let p = &f.params;
    let expected = f.missile_expected(h, t);
    let r = p.rand_min + rng.rand(p.rand_max - p.rand_min + 1, "Engagement hit");
    let raw = (expected as i64 * r as i64 / 100).clamp(1, i32::MAX as i64) as i32;
    let dmg = raw.min((s.hp[t] - f.floor(h, t)).max(0));
    Some(Hit { target: t as FighterIdx, dmg, expected, r, crit: false, miss: false, killed: dmg >= s.hp[t], withdrew: false, splash: false, guarded: None })
}

/// A ship's shot into a battle on the coast (docs/NAVAL.md, 4.7): fighter `h` (alone on its side,
/// off the field) hits one enemy once, as a SHOOT from outside the field: SHOOT's reach, the
/// normal choice without nearby first, the damage of a SHOOT hit ([`Formation::expected`], the
/// ground's rules included) times `shore_pct`; no miss, no crit, no splash, no withdrawal; r drawn
/// ("Engagement hit"). It never takes the target below 1 HP. `None` (nothing drawn): no target in
/// reach.
pub fn shore_shot(f: &Formation, h: usize, rng: &mut impl BattleRng) -> Option<Hit> {
    let s = State::new(f);
    let list = f.reach(&s, h, ActionKind::Shoot);
    let t = f.choose_with(&s, h, ActionKind::Shoot, 1, &list, true)?;
    let p = &f.params;
    let expected = (f.expected(h, t, ActionKind::Shoot, 1, false) as i64 * p.shore_pct.max(0) as i64 / 100) as i32;
    let r = p.rand_min + rng.rand(p.rand_max - p.rand_min + 1, "Engagement hit");
    let raw = (expected as i64 * r as i64 / 100).clamp(1, i32::MAX as i64) as i32;
    let dmg = raw.min((s.hp[t] - 100).max(0)).min((s.hp[t] - f.floor(h, t)).max(0));
    Some(Hit { target: t as FighterIdx, dmg, expected, r, crit: false, miss: false, killed: false, withdrew: false, splash: false, guarded: None })
}

struct Run<'a> {
    f: &'a Formation,
    s: State,
    log: bool,
    events: Vec<Event>,
    kills: Vec<Kill>,
    dealt: Vec<i32>,
    fate: Vec<Fate>,
    rolled: Vec<i32>,
    healed: Vec<i32>,
    was_healed: Vec<i32>,
    round: u8,
    pass: u8,
    /// The damage spell of the action being fought, when a Wonder rolled one.
    spell_now: Option<Spell>,
    effects: training::Effects,
    /// Card: the speed each side's drums gave it for the battle's first pass (more_cards.rs).
    drummed: [i32; 2],
    /// The bodyguards that have taken a hit for an ally.
    guarded: Vec<bool>,
    /// The passes begun in the battle (the first pass is the battle's first: drums, madness; the
    /// second ends them, and an Abjurer ends the enemy's charms then).
    begun: u32,
    /// The kills that created a unit, and the fighters that entered the field since the last
    /// event (`spawn.rs`).
    spawned: Vec<spawn::Spawned>,
    entered_now: Vec<Entry>,
}

impl Formation {
    /// The actions `i` has from row `row`.
    fn actions_at(&self, i: usize, row: u8) -> RowActions {
        self.fighters[i].actions.get(row as usize).copied().unwrap_or_default()
    }

    /// `t`'s threat for a charge: its A times its actions from its current row.
    pub fn threat(&self, s: &State, t: usize) -> i64 {
        let a = self.actions_at(t, s.row[t]);
        if a.kind == ActionKind::None {
            0
        } else {
            self.fighters[t].a.max(0) as i64 * a.count.max(0) as i64
        }
    }

    /// The units on the field of side `side` standing in lane `lane`.
    fn lane_units<'s>(&'s self, s: &'s State, side: Side, lane: u8) -> impl Iterator<Item = usize> + 's {
        (0..self.len()).filter(move |&i| s.on_field(i) && self.fighters[i].side == side && self.fighters[i].lanes().contains(&lane))
    }

    /// Who an action of `kind` (as fought) by `h` can hit: STRIKE and a CHARGE where flanking
    /// does not work the front unit of each enemy lane; SHOOT, SPELL and BOMBARD the backmost,
    /// but a Sentinel standing in a lane takes the SHOOT and SPELL aimed down it, and BOMBARD
    /// takes the Sentinels on the field first (docs/SIEGES.md); STAB and a CHARGE where flanking
    /// works every enemy on the field; less the targets at `h`'s combat limit. In fighter order.
    pub fn reach(&self, s: &State, h: usize, kind: ActionKind) -> Vec<usize> {
        // Card: a mad fighter's foes are its own side.
        let foe = self.foe_of(s, h);
        let mut list: Vec<usize> = Vec::new();
        // Card: a charge that reaches anywhere; arrows at the walls (more_cards.rs).
        let primary = self.fighters[h].skills.primary;
        if primary == Some(A::WitchHunter) {
            let preferred = self.priority_reach(s, h, foe);
            if !preferred.is_empty() {
                return preferred;
            }
        }
        let everyone = primary == Some(A::Marksman) || kind == ActionKind::Stab || (kind == ActionKind::Charge && self.flanks(h));
        if self.kit_walls_first(h, kind) {
            let walls: Vec<usize> = (0..self.len()).filter(|&t| s.on_field(t) && self.fighters[t].side == foe && self.fighters[t].fixed && s.hp[t] > self.floor(h, t)).collect();
            if !walls.is_empty() {
                return walls;
            }
        }
        if everyone {
            list.extend((0..self.len()).filter(|&t| s.on_field(t) && self.fighters[t].side == foe));
        } else if matches!(kind, ActionKind::Strike | ActionKind::Charge) || kind.ranged() {
            for lane in 0..self.lanes[foe.index()] {
                let mut units = self.lane_units(s, foe, lane);
                let pick = if kind.ranged() {
                    let units: Vec<usize> = units.collect();
                    // Card: a shield bearer in the front row takes them too (more_cards.rs).
                    let wall = units.iter().copied().find(|&t| self.fighters[t].fixed && kind != ActionKind::Bombard).or_else(|| units.iter().copied().find(|&t| self.kit_intercepts(t, s.row[t], kind)));
                    wall.or_else(|| units.iter().copied().max_by_key(|&t| s.row[t]))
                } else {
                    units.by_ref().min_by_key(|&t| s.row[t])
                };
                if let Some(t) = pick {
                    list.push(t);
                }
            }
            list.sort_unstable();
            list.dedup();
        }
        list.retain(|&t| t != h && s.hp[t] > self.floor(h, t));
        list
    }

    /// The (lane, row) order of the field: ties go by it, never by list order.
    fn place(&self, s: &State, x: usize, y: usize) -> std::cmp::Ordering {
        (self.fighters[x].lane, s.row[x], x).cmp(&(self.fighters[y].lane, s.row[y], y))
    }

    /// The lane distance of `x` and `y` (of either side: lanes are numbered the same on both): the
    /// least over their lanes (a large unit's are both of its lanes).
    pub fn lane_distance(&self, x: usize, y: usize) -> u8 {
        let (fx, fy) = (&self.fighters[x], &self.fighters[y]);
        fx.lanes().flat_map(|a| fy.lanes().map(move |c| a.abs_diff(c))).min().unwrap_or(0)
    }

    /// `h`'s target among `list` for an action of `kind` (as fought) in round `round` (spec 1.5):
    /// a flanker takes the anti-flank units of the list first; then, but for a charge where
    /// flanking works, the units within one lane of it come first (nearby first: the rest only
    /// when none of them is in the list); then a charge where flanking works takes the highest
    /// threat for its HP left; otherwise, if this hit's expected damage would kill some, the one
    /// with the highest A among them, else the one it hurts most for its HP left. Ties by the
    /// higher A, then lane, then row. The expected damage is capped at what `h`'s combat limit
    /// lets it take (a siege engine kills no one). A splash's centre is chosen so too.
    pub fn choose(&self, s: &State, h: usize, kind: ActionKind, round: i32, list: &[usize]) -> Option<usize> {
        self.choose_with(s, h, kind, round, list, false)
    }

    /// [`Formation::choose`], for a hit on the field or (`missile`) a missile's strike, which
    /// comes from outside the field: no nearby first, its own expected damage
    /// ([`Formation::missile_expected`]).
    pub fn choose_with(&self, s: &State, h: usize, kind: ActionKind, round: i32, list: &[usize], missile: bool) -> Option<usize> {
        self.choose_at(s, h, kind, round, 1, list, missile)
    }

    /// [`Formation::choose_with`] in pass `pass` of round `round` (the hit's expected damage with
    /// `h`'s percentage for the pass).
    #[allow(clippy::too_many_arguments)]
    pub fn choose_at(&self, s: &State, h: usize, kind: ActionKind, round: i32, pass: i32, list: &[usize], missile: bool) -> Option<usize> {
        self.choose_cast(s, h, kind, round, pass, list, missile, None)
    }

    /// [`Formation::choose_at`] for a cast of `cast` (an innate spell: its power and magic) in
    /// place of `h`'s own spell; `None`: its own.
    #[allow(clippy::too_many_arguments)]
    fn choose_cast(&self, s: &State, h: usize, kind: ActionKind, round: i32, pass: i32, list: &[usize], missile: bool, cast: Option<Spell>) -> Option<usize> {
        use std::cmp::Ordering;
        let (power, magic) = cast.map_or((self.fighters[h].spell.power, None), |sp| (sp.power, sp.magic));
        let mut pool: Vec<usize> = list.to_vec();
        if self.fighters[h].flanker && pool.iter().any(|&t| self.fighters[t].anti_flank) {
            pool.retain(|&t| self.fighters[t].anti_flank);
        }
        // Its preferred prey first, wherever it stands in reach (docs/UNIT_ROLES.md, L8).
        let prefer = self.fighters[h].prefer;
        let hunting = prefer != 0 && pool.iter().any(|&t| self.fighters[t].class_bit & prefer != 0);
        if hunting {
            pool.retain(|&t| self.fighters[t].class_bit & prefer != 0);
        }
        if !missile && !hunting && !(kind == ActionKind::Charge && self.flanks(h)) && pool.iter().any(|&t| self.lane_distance(h, t) <= 1) {
            pool.retain(|&t| self.lane_distance(h, t) <= 1);
        }
        let a = |t: usize| self.fighters[t].a;
        let hp = |t: usize| s.hp[t].max(1) as i64;
        let tie = |x: usize, y: usize| a(y).cmp(&a(x)).then_with(|| self.place(s, x, y));
        if kind == ActionKind::Charge && self.flanks(h) {
            // threat_x / hp_x > threat_y / hp_y  <=>  threat_x * hp_y > threat_y * hp_x
            let scored: Vec<(usize, i64)> = pool.iter().map(|&t| (t, self.threat(s, t))).collect();
            return scored.into_iter().min_by(|&(x, tx), &(y, ty)| (ty * hp(x)).cmp(&(tx * hp(y))).then_with(|| tie(x, y))).map(|(t, _)| t);
        }
        // Each candidate's expected damage, capped at what the hitter's limit lets it take, and
        // whether it would kill.
        let scored: Vec<(usize, i64, bool)> = pool
            .iter()
            .map(|&t| {
                let floor = self.floor(h, t);
                let e = if missile { self.missile_expected(h, t) } else { self.expected_magic(h, t, kind, round, pass, Extra::Target, power, magic) };
                let e = (e as i64).min((s.hp[t] - floor).max(0) as i64);
                (t, e, floor == 0 && e >= s.hp[t] as i64)
            })
            .collect();
        // share_x = e_x / hp_x, compared by cross-multiplication
        let by_share = |(x, ex): (usize, i64), (y, ey): (usize, i64)| -> Ordering { (ey * hp(x)).cmp(&(ex * hp(y))) };
        if scored.iter().any(|c| c.2) {
            return scored
                .into_iter()
                .filter(|c| c.2)
                .min_by(|&(x, ex, _), &(y, ey, _)| a(y).cmp(&a(x)).then_with(|| by_share((x, ex), (y, ey))).then_with(|| self.place(s, x, y)))
                .map(|c| c.0);
        }
        scored.into_iter().min_by(|&(x, ex, _), &(y, ey, _)| by_share((x, ex), (y, ey)).then_with(|| tie(x, y))).map(|c| c.0)
    }

    /// The neighbours of `c` on the field: beside it in its row, in front of and behind it in
    /// its lanes; in (lane, row) order.
    pub fn neighbours(&self, s: &State, c: usize) -> Vec<usize> {
        let fc = &self.fighters[c];
        let mut out: Vec<usize> = (0..self.len())
            .filter(|&t| t != c && s.on_field(t) && self.fighters[t].side == fc.side)
            .filter(|&t| {
                let ft = &self.fighters[t];
                let shares = fc.lanes().any(|l| ft.lanes().contains(&l));
                if s.row[t] == s.row[c] {
                    !shares && fc.lanes().any(|l| ft.lanes().any(|m| (l as i32 - m as i32).abs() == 1))
                } else {
                    (s.row[t] as i32 - s.row[c] as i32).abs() == 1 && shares
                }
            })
            .collect();
        out.sort_by(|&x, &y| self.place(s, x, y));
        out
    }

    /// The extra targets of an attack pattern on target `c` (docs/UNIT_ROLES.md), on the field, in
    /// (lane, row) order: VOLLEY the unit an action of `kind` would hit in each lane beside `c`'s
    /// (the backmost, a Sentinel first for a shot or spell; the front for a strike); PIERCE every
    /// other unit in `c`'s lanes; SWEEP every other unit in `c`'s row; CLEAVE the front unit of
    /// each lane beside `c`'s; TRAMPLE the nearest unit behind `c` in its lanes.
    pub fn pattern_targets(&self, s: &State, c: usize, kind: ActionKind, pattern: AttackPattern) -> Vec<usize> {
        let fc = &self.fighters[c];
        let side = fc.side;
        let lanes = self.lanes[side.index()];
        let ours = |t: usize| t != c && s.on_field(t) && self.fighters[t].side == side;
        let shares = |t: usize| self.fighters[t].lanes().any(|l| fc.lanes().contains(&l));
        let beside: Vec<u8> = {
            let (lo, hi) = (*fc.lanes().start(), *fc.lanes().end());
            let mut v = Vec::new();
            if lo > 0 {
                v.push(lo - 1);
            }
            if hi + 1 < lanes {
                v.push(hi + 1);
            }
            v
        };
        let lane_pick = |lane: u8, back: bool| -> Option<usize> {
            let units: Vec<usize> = (0..self.len()).filter(|&t| ours(t) && self.fighters[t].lanes().contains(&lane)).collect();
            if back {
                // Card: a shield bearer in the front row takes them too (more_cards.rs).
                let wall = units.iter().copied().find(|&t| self.fighters[t].fixed && kind != ActionKind::Bombard).or_else(|| units.iter().copied().find(|&t| self.kit_intercepts(t, s.row[t], kind)));
                wall.or_else(|| units.iter().copied().max_by_key(|&t| (s.row[t], std::cmp::Reverse(t))))
            } else {
                units.iter().copied().min_by_key(|&t| (s.row[t], t))
            }
        };
        let mut out: Vec<usize> = match pattern {
            AttackPattern::Single => Vec::new(),
            AttackPattern::Volley => beside.iter().filter_map(|&l| lane_pick(l, kind.ranged())).collect(),
            AttackPattern::Cleave => beside.iter().filter_map(|&l| lane_pick(l, false)).collect(),
            AttackPattern::Pierce => (0..self.len()).filter(|&t| ours(t) && shares(t)).collect(),
            AttackPattern::Sweep => (0..self.len()).filter(|&t| ours(t) && s.row[t] == s.row[c]).collect(),
            AttackPattern::Trample => (0..self.len()).filter(|&t| ours(t) && shares(t) && s.row[t] > s.row[c]).min_by_key(|&t| (s.row[t], t)).into_iter().collect(),
        };
        out.sort_by(|&x, &y| self.place(s, x, y));
        out.dedup();
        out.retain(|&t| t != c);
        out
    }

    /// The most hurt of `h`'s allies on the field (itself included; the most HP missing, ties by
    /// lane then row), if any is hurt.
    pub fn heal_target(&self, s: &State, h: usize) -> Option<usize> {
        let side = self.fighters[h].side;
        let missing = |t: usize| self.fighters[t].max_hp * 100 - s.hp[t];
        (0..self.len())
            .filter(|&t| s.on_field(t) && self.fighters[t].side == side && !self.fighters[t].fixed && !self.fighters[t].healing_blocked && missing(t) > 0)
            .min_by(|&x, &y| missing(y).cmp(&missing(x)).then_with(|| self.place(s, x, y)))
    }

    fn side_down(&self, s: &State, side: Side) -> bool {
        // Card: illusions do not hold the field.
        !(0..self.len()).any(|i| self.fighters[i].side == side && s.on_field(i) && !self.fighters[i].magic.illusion)
    }
}

impl<'a> Run<'a> {
    fn new(f: &'a Formation, log: bool) -> Run<'a> {
        let n = f.len();
        Run {
            f,
            s: State::new(f),
            log,
            events: Vec::new(),
            kills: Vec::new(),
            dealt: vec![0; n * n],
            fate: vec![Fate::Standing; n],
            rolled: vec![0; n],
            healed: vec![0; n],
            was_healed: vec![0; n],
            round: 0,
            pass: 0,
            spell_now: None,
            effects: training::Effects::new(f),
            drummed: [0; 2],
            guarded: vec![false; f.len()],
            begun: 0,
            spawned: Vec::new(),
            entered_now: Vec::new(),
        }
    }

    fn run(mut self, rng: &mut impl BattleRng) -> Outcome {
        let f = self.f;
        debug_assert_eq!(f.validate(), Ok(()));
        let p = f.params;
        // The battle's start: chance first strikes, in fighter order.
        for i in 0..f.len() {
            let x = &f.fighters[i];
            if x.chance_first_strikes > 0 {
                self.rolled[i] = rng.rand(x.chance_first_strikes + 1, "Engagement first strikes");
            }
            self.s.speed[i] = x.speed + p.first_strike_speed * (x.first_strikes.max(0) + self.rolled[i]);
            // Wading: the attacker's units that do not cross rivers freely act slower for the
            // battle, never below 0.
            if f.ground.crossing && x.side == Side::Attacker && !x.river {
                let sp = self.s.speed[i];
                self.s.speed[i] = (sp - p.wading_speed.max(0)).max(sp.min(0));
            }
        }
        // Card: the pre-battle hexes, the charms and hexes and the opening casts.
        self.magic_start(rng);
        self.finish_bursts(rng);
        self.finish_burns(rng);
        self.finish_bursts(rng);
        let mut ended = f.side_down(&self.s, Side::Attacker) || f.side_down(&self.s, Side::Defender);
        let mut round = 1;
        while round <= p.rounds && !ended {
            self.round = round as u8;
            let passes = (0..f.len())
                .filter(|&i| self.s.on_field(i) && f.fighters[i].skills.commander.is_none())
                .map(|i| f.actions_at(i, self.s.row[i]))
                .filter(|a| a.kind != ActionKind::None)
                .map(|a| a.count)
                .max()
                .unwrap_or(0);
            for k in 1..=passes {
                self.pass = k as u8;
                self.begun += 1;
                // The battle's first pass and its second (the drums, the madness, the Abjurer).
                self.kit_pass(self.begun);
                self.magic_pass(self.begun);
                let acts = |s: &State, i: usize| {
                    let a = f.actions_at(i, s.row[i]);
                    f.fighters[i].skills.commander.is_none() && s.on_field(i) && a.kind != ActionKind::None && a.count >= k
                };
                let mut movers: Vec<(usize, i32)> = Vec::new();
                for i in 0..f.len() {
                    if acts(&self.s, i) {
                        movers.push((i, rng.rand(COIN, "Engagement order")));
                    }
                }
                movers.sort_by(|&(x, cx), &(y, cy)| self.initiative(y).cmp(&self.initiative(x)).then(cx.cmp(&cy)).then(x.cmp(&y)));
                for (m, _) in movers {
                    if !acts(&self.s, m) {
                        continue;
                    }
                    self.act(m, rng);
                    self.finish_bursts(rng);
                    if f.side_down(&self.s, Side::Attacker) || f.side_down(&self.s, Side::Defender) {
                        ended = true;
                        break;
                    }
                }
                self.finish_burns(rng);
                self.finish_bursts(rng);
                if ended || f.side_down(&self.s, Side::Attacker) || f.side_down(&self.s, Side::Defender) {
                    ended = true;
                    break;
                }
                // Card: after a round's first pass, when the battle goes on (Templar).
                if k == 1 && (passes > 1 || round < p.rounds) {
                    self.arms_pass_end();
                }
            }
            round += 1;
        }
        let n = f.len();
        let fighters = (0..n)
            .map(|i| {
                let taken = (0..n).map(|h| self.dealt[h * n + i]).sum();
                let dealt = (0..n).map(|t| self.dealt[i * n + t]).sum();
                End {
                    hp: self.s.hp[i],
                    row: self.s.row[i],
                    speed: self.s.speed[i],
                    rolled_first_strikes: self.rolled[i],
                    fate: self.fate[i],
                    dealt,
                    taken,
                    healed: self.healed[i],
                    was_healed: self.was_healed[i],
                }
            })
            .collect();
        Outcome {
            fighters,
            kills: self.kills,
            rounds: self.round,
            down: [f.side_down(&self.s, Side::Attacker), f.side_down(&self.s, Side::Defender)],
            events: self.events,
            dealt: self.dealt,
            spawned: self.spawned,
        }
    }

    /// Fighter `h` acts once from its current row.
    fn act(&mut self, h: usize, rng: &mut impl BattleRng) {
        if self.magic_skip(h) {
            return;
        }
        self.act_kind(h, None, rng);
        if self.s.on_field(h) {
            self.mutation(h, rng);
        }
    }

    /// Fighter `h` acts once from its current row, or (`forced`, card: an opening cast) with an
    /// action of that kind, its damage spell for a SPELL.
    fn act_kind(&mut self, h: usize, forced: Option<ActionKind>, rng: &mut impl BattleRng) {
        self.act_cast(h, forced, None, rng)
    }

    /// [`Run::act_kind`], or (`innate`) fighter `h`'s innate damage spell, cast as a SPELL at its
    /// own magic (a Wonder rolls its outcome; a damage outcome at that magic too).
    fn act_cast(&mut self, h: usize, forced: Option<ActionKind>, innate: Option<Spell>, rng: &mut impl BattleRng) {
        let f = self.f;
        let forced = if innate.is_some() { Some(ActionKind::Spell) } else { forced };
        let round = self.round as i32;
        let row_kind = forced.unwrap_or_else(|| f.arms_kind(h, f.actions_at(h, self.s.row[h]).kind, round, self.pass));
        // Card: a charge that reaches anywhere (more_cards.rs).
        let kind = if row_kind == ActionKind::Charge && !f.flanks(h) { ActionKind::Strike } else { row_kind };
        // Card: grounded charges, a Spellsword's first strike.
        let kind = self.magic_kind(h, kind);
        let mut ev = Event {
            round: self.round,
            pass: self.pass,
            actor: h as FighterIdx,
            kind,
            spell: if kind == ActionKind::Spell { innate.map_or(f.fighters[h].spell.id, |sp| sp.id) } else { None },
            target: None,
            hits: Vec::new(),
            heal: None,
            knocked: None,
            note: None,
            entered: Vec::new(),
            charmed: Vec::new(),
        };
        self.spell_now = innate;
        if f.arms_held(h, kind, round, self.pass) {
            ev.note = Some(Note::Held);
            self.push(ev);
            return;
        }
        // Card: a caster's illusions with its first spell action.
        if kind == ActionKind::Spell && forced.is_none() && self.magic_summon(h, ev.clone()) {
            return;
        }
        // A heal spell in place of the damage spell when an ally is hurt by at least half its heal.
        if let (ActionKind::Spell, Some(hs), None) = (kind, f.fighters[h].heal_spell, forced) {
            let p = &f.params;
            let half = p.base_damage.max(0) * hs.pct.max(0) / 2;
            if let Some(t) = f.heal_target(&self.s, h).filter(|&t| f.fighters[t].max_hp * 100 - self.s.hp[t] >= half) {
                ev.kind = ActionKind::Heal;
                ev.spell = Some(hs.id);
                self.heal(h, t, hs.pct, hs.pattern, ev, rng);
                return;
            }
        }
        // A heal or illusion uses this same action. Otherwise command every surviving
        // bound creature once. When none remain the wizard resumes its ordinary attack.
        if forced.is_none() && (kind != ActionKind::Heal || f.heal_target(&self.s, h).is_none()) && self.command(h, rng) {
            return;
        }
        // A Wonder: its outcome by a roll of its weights, cast as its own spell would be.
        if kind == ActionKind::Spell && !f.fighters[h].wonder.is_empty() {
            let w = &f.fighters[h].wonder;
            let total: i32 = w.iter().map(|&(x, _)| x.max(0)).sum();
            let mut roll = rng.rand(total.clamp(1, 0xFFFF), "Engagement wonder");
            let outcome = w.iter().find(|&&(x, _)| {
                roll -= x.max(0);
                roll < 0
            });
            match outcome.map(|&(_, o)| o) {
                Some(WonderOutcome::Charm(id, c)) => {
                    self.charm(h, id, c, ev);
                    return;
                }
                Some(WonderOutcome::Heal(hs)) => {
                    ev.kind = ActionKind::Heal;
                    ev.spell = Some(hs.id);
                    match f.heal_target(&self.s, h) {
                        Some(t) => self.heal(h, t, hs.pct, hs.pattern, ev, rng),
                        None => {
                            ev.note = Some(Note::NoOneHurt);
                            self.push(ev);
                        }
                    }
                    return;
                }
                Some(WonderOutcome::Damage(sp)) => {
                    ev.spell = sp.id;
                    // An innate Wonder's damage outcome is cast at the innate magic.
                    self.spell_now = Some(match innate.and_then(|i| i.magic) {
                        Some(m) => sp.at_magic(m),
                        None => sp,
                    });
                }
                None => {}
            }
        }
        if kind == ActionKind::Heal {
            match f.heal_target(&self.s, h) {
                // Card: the Halo's revive is a heal too.
                None if self.magic_revive(h, &ev) => {}
                None => {
                    ev.note = Some(Note::NoOneHurt);
                    self.push(ev);
                }
                Some(t) => {
                    let pct = f.fighters[h].heal_pct.unwrap_or(f.params.heal_pct);
                    let pattern = f.fighters[h].patterns[self.s.row[h] as usize];
                    self.heal(h, t, pct, pattern, ev, rng);
                }
            }
            return;
        }
        // Crazed: the attack may go at the nearest unit of its own side (more_cards.rs).
        let c = if let Some(t) = self.wild_target(h, rng) {
            ev.note = Some(Note::Wild);
            t
        } else {
            let list = self.attack_targets(h, kind, false);
            let Some(c) = f.choose_cast(&self.s, h, kind, round, self.pass as i32, &list, false, innate.and(self.spell_now)) else {
                ev.note = Some(Note::NoTarget);
                self.push(ev);
                return;
            };
            // Card: a familiar takes the first spell or shot aimed at its caster.
            self.magic_intercept(h, c, kind)
        };
        ev.target = Some(c as FighterIdx);
        if self.first_dodge(h, c, kind, rng) || kind.physical() && rng.rand(100, "Engagement miss") < self.miss_chance(kind, h, c) {
            ev.hits.push(Hit { target: c as FighterIdx, dmg: 0, expected: 0, r: 0, crit: false, miss: true, killed: false, withdrew: false, splash: false, guarded: None });
            self.push(ev);
            return;
        }
        let crit = self.critical(h, c, kind, rng);
        let spell = self.spell_now.unwrap_or(f.fighters[h].spell);
        // An attack pattern's extra hits take the place of a collateral splash; a known spell's
        // splash stays the spell's.
        let sp = spread(&f.params, kind, &spell, || f.arms_pattern(h, self.s.row[h], kind, round, self.pass), f.collateral_splash(h, kind));
        let (spell_splash, pattern, pattern_pct, collateral) = (sp.spell_splash, sp.pattern, sp.pattern_pct, sp.collateral);
        let around = match pattern_pct {
            Some(_) => f.pattern_targets(&self.s, c, kind, pattern),
            None if spell_splash || collateral => f.neighbours(&self.s, c),
            None => Vec::new(),
        };
        let hit = self.hit(h, c, kind, crit, Extra::Target, f.floor(h, c), rng);
        ev.hits.push(hit);
        for t in around {
            let floor = if collateral { f.splash_floor(h, t) } else { f.floor(h, t) };
            let shielded = collateral && f.fighters[t].collateral_protection >= 100;
            if self.s.on_field(t) && self.s.hp[t] > floor && !shielded {
                let extra = match pattern_pct {
                    Some(pct) => Extra::Pattern(pct),
                    None => Extra::Splash,
                };
                let hit = self.hit(h, t, kind, false, extra, floor, rng);
                ev.hits.push(hit);
            }
        }
        self.finish_attack(ev, None, rng);
    }

    /// The miss chance of a physical action of `kind` by `h` on `t` ([`Formation::miss_chance`])
    /// with the charms and hexes on both (accuracy, evasion).
    fn miss_chance(&self, kind: ActionKind, h: usize, t: usize) -> i32 {
        let f = self.f;
        let evasion = if self.offensive(h) == Some(A::Marksman) { 0 } else { f.fighters[t].evasion + self.s.eva_mod[t] + self.guard(t, kind) };
        100 - hit_chance(&f.params, kind, f.fighters[h].accuracy + self.s.acc_mod[h] - evasion)
    }

    /// A charm or hex `c` (spell `id`) cast by `h`: on the units of its side on the field (the
    /// front row as it stands, or all), for the rest of the battle; the event names the first.
    pub(crate) fn charm(&mut self, h: usize, id: u32, c: BattleCharm, mut ev: Event) {
        // Card: its rows (front, rear, all), a warded side, the skips it makes and its record.
        let on: Vec<usize> = self.magic_charm_targets(h, &c);
        for &t in &on {
            self.s.dmg_mod[t] += c.damage;
            self.s.taken_mod[t] += c.taken;
            self.s.acc_mod[t] += c.accuracy;
            self.s.eva_mod[t] += c.evasion;
            self.s.crit_mod[t] += c.crit;
            self.s.speed[t] += c.speed;
            self.magic_charm_landed(h, t, &c);
        }
        ev.spell = Some(id);
        ev.target = on.first().map(|&t| t as FighterIdx);
        ev.charmed = on.iter().map(|&t| t as FighterIdx).collect();
        if on.is_empty() {
            ev.note = Some(Note::NoTarget);
        }
        self.push(ev);
    }

    /// A heal by `h` of `pct` percent of a hit on `t` (r drawn): with SWEEP also every other hurt
    /// ally of `t`'s row for the sweep's percentage of the heal, one event each (as the same
    /// action's).
    fn heal(&mut self, h: usize, t: usize, pct: i32, pattern: AttackPattern, ev: Event, rng: &mut impl BattleRng) {
        let f = self.f;
        let p = &f.params;
        let r = self.roll_floor(h, p.rand_min + rng.rand(p.rand_max - p.rand_min + 1, "Engagement heal"));
        let pct = pct * self.healing_pct(h) / 100;
        let amount = (p.base_damage.max(0) as i64 * pct.max(0) as i64 * r as i64 / 100) as i32;
        let row = self.s.row[t];
        let others: Vec<usize> = if pattern == AttackPattern::Sweep {
            (0..f.len())
                .filter(|&u| u != t && self.s.on_field(u) && f.fighters[u].side == f.fighters[h].side && !f.fighters[u].fixed && self.s.row[u] == row)
                .filter(|&u| self.s.hp[u] < f.fighters[u].max_hp * 100)
                .collect()
        } else {
            Vec::new()
        };
        for (k, u) in std::iter::once(t).chain(others).enumerate() {
            if f.fighters[u].healing_blocked { continue; }
            let amt = if k == 0 { amount } else { (amount as i64 * p.sweep_pct.max(0) as i64 / 100) as i32 };
            let got = amt.min(f.fighters[u].max_hp * 100 - self.s.hp[u]).max(0);
            self.s.hp[u] += got;
            self.healed[h] += got;
            self.was_healed[u] += got;
            let mut e = ev.clone();
            e.target = Some(u as FighterIdx);
            e.heal = Some(Heal { target: u as FighterIdx, amount: got, r });
            self.push(e);
        }
        if self.offensive(h) == Some(A::Physician) { self.recover(h, f.fighters[h].max_hp * 10); }
        // Card: the Halo.
        self.magic_revive(h, &ev);
    }

    /// One hit of `h` on `t` (`crit`; its target or an `extra` hit), never below `floor`: r, the
    /// target's armor off a physical hit (unless `h` pierces it; at least 1 centi-HP), then a
    /// withdrawal from a killing hit (none from a hit of a pursuer).
    #[allow(clippy::too_many_arguments)]
    fn hit(&mut self, h: usize, t: usize, kind: ActionKind, crit: bool, extra: Extra, floor: i32, rng: &mut impl BattleRng) -> Hit {
        let f = self.f;
        let power = self.spell_now.map_or(f.fighters[h].spell.power, |sp| sp.power);
        // An innate cast's own magic (`Spell::magic`), else the pair's.
        let magic = self.spell_now.and_then(|sp| sp.magic);
        let (round, pass) = (self.round as i32, self.pass as i32);
        self.roll_hit(h, t, kind, crit, extra, floor, |x| f.expected_magic(h, x, kind, round, pass, extra, power, magic), rng)
    }

    /// A hit of `h` on `t`, `expected` its expected damage on any fighter: on `t`, or on the
    /// bodyguard that takes it for `t` ([`Run::bodyguard`]), with the same r and crit.
    #[allow(clippy::too_many_arguments)]
    fn roll_hit(&mut self, h: usize, t: usize, kind: ActionKind, crit: bool, extra: Extra, floor: i32, expected: impl Fn(usize) -> i32, rng: &mut impl BattleRng) -> Hit {
        let p = &self.f.params;
        let r = self.roll_floor(h, p.rand_min + rng.rand(p.rand_max - p.rand_min + 1, "Engagement hit"));
        let mut dmg = self.hit_damage(h, t, kind, crit, extra, floor, expected(t), r);
        // (What the target's own career stops is no killing hit.)
        dmg = self.protected_damage(t, dmg);
        let (mut target, mut guarded) = (t, None);
        if dmg >= self.s.hp[t] {
            if let Some(b) = self.bodyguard(h, t) {
                self.guarded[b] = true;
                // (A hit that kills `t` has no floor, so none on its bodyguard.)
                dmg = self.hit_damage(h, b, kind, crit, extra, 0, expected(b), r);
                (target, guarded) = (b, Some(t as FighterIdx));
            }
        }
        // Card: a Spellbreaker's hit dispels whom it lands on.
        self.magic_dispel_hit(h, target);
        let hit = Hit { target: target as FighterIdx, dmg, expected: expected(target), r, crit, miss: false, killed: false, withdrew: false, splash: extra != Extra::Target, guarded };
        self.apply_hit(h, target, hit, rng)
    }

    /// The fighter that takes a killing hit of `h` for `t`: the nearest ally in front of `t` in one of
    /// its lanes, a bodyguard that has not done so in this battle (a large unit may have two: the one
    /// with the most HP, ties: the first). None for an illusion. One hit is passed on once: no
    /// bodyguard takes it for another.
    fn bodyguard(&self, h: usize, t: usize) -> Option<usize> {
        let (f, s) = (self.f, &self.s);
        if f.fighters[t].magic.illusion {
            return None;
        }
        let ahead = |lane: u8| {
            (0..f.len())
                .filter(|&b| s.on_field(b) && f.fighters[b].side == f.fighters[t].side && s.row[b] < s.row[t] && f.fighters[b].lanes().contains(&lane))
                .max_by_key(|&b| s.row[b])
        };
        f.fighters[t]
            .lanes()
            .filter_map(ahead)
            .filter(|&b| b != h && f.fighters[b].bodyguard && !self.guarded[b] && !f.fighters[b].magic.illusion)
            .max_by_key(|&b| (s.hp[b], std::cmp::Reverse(b)))
    }

    /// The damage of a hit of `h` on `t` with the roll `r`, at most what takes `t` to `floor`
    /// (before what `t`'s career stops, [`Run::protected_damage`]).
    #[allow(clippy::too_many_arguments)]
    fn hit_damage(&self, h: usize, t: usize, kind: ActionKind, crit: bool, extra: Extra, floor: i32, expected: i32, r: i32) -> i32 {
        let f = self.f;
        let p = &f.params;
        let pct = if crit { p.crit_damage_pct.max(0) as i64 } else { 100 };
        // The charms and hexes: percent more damage dealt by the hitter and taken by the target.
        let mods = (100 + self.s.dmg_mod[h]).max(0) as i64 * (100 + self.s.taken_mod[t]).max(0) as i64;
        let mods = mods * self.arms_dealt_pct(h) / 100;
        // Card: a dispelled fighter fights without its dispellable promotions.
        let mods = mods * self.magic_hit_pct(h, t, kind) / 100;
        let mods = mods * self.personal_damage_pct(h, t, kind) / 100;
        let mut raw = (expected as i64 * pct * r as i64 / 10_000 * mods / 10_000).clamp(1, i32::MAX as i64) as i32;
        if kind.physical() && !f.fighters[h].pierce {
            raw = (raw - f.fighters[t].armor.max(0) - self.cover(t)).max(1);
        }
        // Card: a spell's hit takes an illusion's HP.
        let raw = self.magic_landed(t, kind, raw.saturating_add(self.forged(h, extra)));
        // Card: no spell damage on a fighter immune to spells (more_cards.rs).
        let raw = self.kit_landed(t, kind, raw);
        raw.min((self.s.hp[t] - floor).max(0))
    }

    fn apply_hit(&mut self, h: usize, t: usize, mut out: Hit, rng: &mut impl BattleRng) -> Hit {
        let f = self.f;
        let dmg = self.protected_damage(t, out.dmg);
        out.dmg = dmg;
        if dmg >= self.s.hp[t] {
            let x = &f.fighters[t];
            let may_flee = x.withdraw_pct > 0 && !(x.side == Side::Defender && f.ground.city) && !f.fighters[h].pursuit;
            // Card: Contingency's recall takes the place of the kill (no roll).
            if self.magic_recall(t) || (may_flee && rng.rand(100, "Engagement withdraw") < x.withdraw_pct) {
                self.s.gone[t] = true;
                self.fate[t] = Fate::Withdrew { round: self.round };
                out.withdrew = true;
                out.dmg = 0;
            } else {
                out.dmg = self.s.hp[t];
                self.dealt[h * f.len() + t] += self.s.hp[t];
                self.s.hp[t] = 0;
                self.s.alive[t] = false;
                self.fate[t] = Fate::Fell { by: h as FighterIdx, round: self.round };
                self.kills.push(Kill { victim: t as FighterIdx, killer: h as FighterIdx, round: self.round });
                out.killed = true;
                if f.fighters[t].death_burst > 0 {
                    self.effects.bursts.push(t);
                }
                // A unit the kill creates enters the field (spawn.rs).
                self.spawn_on_kill(h, t, rng);
            }
        } else {
            self.s.hp[t] -= dmg;
            self.dealt[h * f.len() + t] += dmg;
        }
        out
    }

    /// A melee crit's knock-back: `t` moves back a row if it is on the field, not in the rear and
    /// every cell behind it is free.
    fn knock_back(&mut self, t: usize) -> Option<Knock> {
        let f = self.f;
        let row = self.s.row[t];
        if !self.s.on_field(t) || row as usize + 1 >= ROWS || f.anchored(t) {
            return None;
        }
        let ft = &f.fighters[t];
        let blocked = (0..f.len()).any(|u| {
            u != t && self.s.on_field(u) && f.fighters[u].side == ft.side && self.s.row[u] == row + 1 && f.fighters[u].lanes().any(|l| ft.lanes().contains(&l))
        });
        if blocked {
            return None;
        }
        self.s.row[t] = row + 1;
        Some(Knock { unit: t as FighterIdx, swap: None, from: row, to: row + 1 })
    }

    fn push(&mut self, mut ev: Event) {
        // The units its kills created enter the field with it (spawn.rs).
        let entered = std::mem::take(&mut self.entered_now);
        if self.log {
            ev.entered.extend(entered);
            self.events.push(ev);
        }
    }
}

/// The auto formation's order of a unit's kind (the action of the row it prefers), lowest first:
/// anti-flanking strikers, strikers, shooters, chargers, casters, healers, bombards, stabbers
/// (docs/ENGAGEMENTS.md, "The auto formation"), then units that do nothing.
pub fn kind_pick_order(kind: ActionKind, anti_flank: bool) -> i32 {
    match kind {
        ActionKind::Strike if anti_flank => 1,
        ActionKind::Strike => 2,
        ActionKind::Shoot => 3,
        ActionKind::Charge => 4,
        ActionKind::Spell => 5,
        ActionKind::Heal => 6,
        ActionKind::Bombard => 7,
        ActionKind::Stab => 8,
        ActionKind::None => 9,
    }
}

/// A unit the auto formation may place ([`auto_arrange`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// Its kind's place in the auto formation's order ([`kind_pick_order`], lowest first).
    pub pick_order: i32,
    /// Its rank preference: the rows in the order it is placed in them (`engage_row_order`).
    pub row_order: [u8; ROWS],
    pub large: bool,
    /// Its strength with its promotions (any consistent scale; a large unit counts double).
    pub value: i64,
    /// Not below `ENGAGEMENT_AUTO_MIN_HP_PERCENT` of its HP: preferred within its kind.
    pub healthy: bool,
    /// It may fill the river slots (`bRiver`: it crosses rivers freely): only such units fill the
    /// slots above `ordinary` ([`auto_arrange`]).
    pub river: bool,
    /// Places it keeps free beyond its own cells for the units it brings into the battle (a
    /// caster's summons); the selection counts them, at most the slots less its own size.
    pub reserve: i32,
    /// It takes a hit that would kill the ally behind it ([`Fighter::bodyguard`]).
    pub bodyguard: bool,
}

impl Candidate {
    fn size(&self) -> i32 {
        1 + self.large as i32
    }

    /// The places it takes in the selection: its size and its reserve, at most `slots` (it always
    /// fits on its own).
    fn places(&self, slots: i32) -> i32 {
        (self.size() + self.reserve.max(0)).min(slots.max(self.size()))
    }

    /// Its value for the order of choice (a large unit's counts double).
    fn weight(&self) -> i64 {
        self.value * if self.large { 2 } else { 1 }
    }
}

/// Where the auto formation puts a candidate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Index into the candidates.
    pub unit: usize,
    pub lane: u8,
    pub row: u8,
}

/// The rules' auto formation (the prototype's `autoArrange`): one
/// unit of each kind first, in the kinds' pick order, then the rest in that order, each kind's
/// healthy units first and the strongest first (a large unit's value counts double), while the
/// slots last (a large unit needs 2; units that cannot fill river slots at most `ordinary` of
/// them: Q9's river rule); then the large units placed first, each unit in the first row of its
/// rank preference with room, the lanes nearest the centre first (then the lower). A unit with no
/// room is left out. In candidate order.
pub fn auto_arrange(cands: &[Candidate], lanes: u8, slots: i32, ordinary: i32) -> Vec<Placement> {
    auto_arrange_around(cands, lanes, slots, ordinary, &[])
}

/// The cells of `n` Sentinels on a side of `lanes` lanes (docs/SIEGES.md): the front row, the
/// lanes nearest the centre first (then the lower); any beyond the front row's lanes in the
/// middle row the same way.
pub fn sentinel_cells(lanes: u8, n: usize) -> Vec<(u8, u8)> {
    let centre = |l: u8| (2 * l as i32 - (lanes as i32 - 1)).abs();
    let mut order: Vec<u8> = (0..lanes).collect();
    order.sort_by_key(|&l| (centre(l), l));
    (0..ROWS as u8).flat_map(|r| order.iter().map(move |&l| (l, r))).take(n).collect()
}

/// The free cells of a side while the auto formation places its units.
struct Grid {
    lanes: usize,
    taken: Vec<[bool; ROWS]>,
}

impl Grid {
    fn new(lanes: u8, blocked: &[(u8, u8)]) -> Grid {
        let mut taken = vec![[false; ROWS]; lanes as usize];
        for &(l, r) in blocked {
            if let Some(cell) = taken.get_mut(l as usize).and_then(|g| g.get_mut(r as usize)) {
                *cell = true;
            }
        }
        Grid { lanes: lanes as usize, taken }
    }

    fn free(&self, l: usize, r: usize) -> bool {
        l < self.lanes && !self.taken[l][r]
    }

    /// Twice the distance from the centre lane: |2l - (lanes - 1)|, a large unit's from l + 1/2.
    fn centre(&self, l: usize, large: bool) -> i32 {
        (2 * l as i32 + large as i32 - (self.lanes as i32 - 1)).abs()
    }

    /// The cell of row `r` the auto formation gives candidate `c` (the lanes nearest the centre
    /// first; `larges_left`: other large units still to place), if any is free.
    fn cell_in_row(&self, c: &Candidate, r: usize, larges_left: usize) -> Option<usize> {
        let mut free: Vec<usize> = (0..self.lanes).filter(|&l| if c.large { self.free(l, r) && self.free(l + 1, r) } else { self.free(l, r) }).collect();
        // With another large unit still to place, a large unit does not split a pair of free
        // cells: it starts after an even run of free cells on its left, so a row of 4 lanes
        // holds two (lanes 0-1 and 2-3). A lone one takes the centre.
        let odd_left = |l: usize| c.large && larges_left > 0 && (0..l).rev().take_while(|&k| !self.taken[k][r]).count() % 2 == 1;
        free.sort_by_key(|&l| (odd_left(l), self.centre(l, c.large), l));
        free.first().copied()
    }

    /// Puts candidate `i` in lane `l`, row `r`.
    fn put(&mut self, out: &mut Vec<Placement>, cands: &[Candidate], i: usize, l: usize, r: usize) {
        self.taken[l][r] = true;
        if cands[i].large {
            self.taken[l + 1][r] = true;
        }
        out.push(Placement { unit: i, lane: l as u8, row: r as u8 });
    }

    /// The placement of `seq`, in that order: each unit in the first row of `rows(c)` with
    /// room. A unit with no room is left out.
    fn place_in_rows(&mut self, out: &mut Vec<Placement>, cands: &[Candidate], seq: &[usize], rows: impl Fn(&Candidate) -> [u8; ROWS]) {
        let mut larges_left = seq.iter().filter(|&&i| cands[i].large).count();
        for &i in seq {
            let c = &cands[i];
            if c.large {
                larges_left -= 1;
            }
            let cell = rows(c).into_iter().map(|r| (r as usize).min(ROWS - 1)).find_map(|r| self.cell_in_row(c, r, larges_left).map(|l| (l, r)));
            if let Some((l, r)) = cell {
                self.put(out, cands, i, l, r);
            }
        }
    }
}

/// [`auto_arrange`] with the cells in `blocked` already taken (a city's Sentinels).
///
/// **Selection.** The candidates in their kinds' pick order, the healthy and then the strongest
/// first within a kind, one of each kind before the rest; each while the slots last (a large unit
/// needs 2; the river rule).
///
/// **Placement.** Large units first, each in the first row of its rank preference with room, the
/// lanes nearest the centre first; then the units of the middle and rear rows change lanes, each in
/// its row, where that puts more of them behind a bodyguard ([`behind_bodyguards`]).
pub fn auto_arrange_around(cands: &[Candidate], lanes: u8, slots: i32, ordinary: i32, blocked: &[(u8, u8)]) -> Vec<Placement> {
    let mut seq = arrange_select(cands, slots, ordinary);
    let mut grid = Grid::new(lanes, blocked);
    let mut out: Vec<Placement> = Vec::new();
    // Stable: large units first, each in the order taken.
    seq.sort_by_key(|&i| !cands[i].large);
    grid.place_in_rows(&mut out, cands, &seq, |c| c.row_order);
    behind_bodyguards(&mut out, cands, lanes, blocked);
    out.sort_by_key(|p| p.unit);
    out
}

/// Changes the lanes of the middle and rear rows' units, each in its row, so that as many as can
/// stand behind a bodyguard (the nearest unit ahead in a lane is one): first those that are no
/// bodyguards themselves, then all, then with the fewest units moved. Nothing moves without a gain.
fn behind_bodyguards(out: &mut [Placement], cands: &[Candidate], lanes: u8, blocked: &[(u8, u8)]) {
    if !out.iter().any(|p| cands[p.unit].bodyguard) {
        return;
    }
    let cells = |p: &Placement| p.lane..=p.lane + cands[p.unit].large as u8;
    let score = |at: &[Placement]| {
        let guarded = |t: &Placement| cells(t).any(|l| at.iter().filter(|b| b.row < t.row && cells(b).contains(&l)).max_by_key(|b| b.row).is_some_and(|b| cands[b.unit].bodyguard));
        let (own, others) = at.iter().filter(|t| guarded(t)).fold((0, 0), |(a, b), t| if cands[t.unit].bodyguard { (a + 1, b) } else { (a, b + 1) });
        (others, own + others)
    };
    let start = out.to_vec();
    let moved = |at: &[Placement]| at.iter().zip(&start).filter(|(a, b)| a.lane != b.lane).count();
    // Every way the movable units stand in their rows, one unit after another.
    let movable: Vec<usize> = (0..out.len()).filter(|&i| out[i].row > 0).collect();
    let mut best = (score(&start), std::cmp::Reverse(0));
    let mut ways: Vec<Vec<u8>> = vec![Vec::new()];
    while let Some(way) = ways.pop() {
        let mut at = start.clone();
        for (&i, &l) in movable.iter().zip(&way) {
            at[i].lane = l;
        }
        if way.len() == movable.len() {
            let new = (score(&at), std::cmp::Reverse(moved(&at)));
            if new > best {
                best = new;
                out.copy_from_slice(&at);
            }
            continue;
        }
        let u = at[movable[way.len()]];
        for lane in (0..lanes).rev() {
            let p = Placement { lane, ..u };
            let clear = |l: u8| {
                l < lanes && !blocked.contains(&(l, u.row)) && movable[..way.len()].iter().all(|&i| at[i].row != u.row || !cells(&at[i]).contains(&l))
            };
            if cells(&p).all(clear) {
                ways.push(way.iter().copied().chain([lane]).collect());
            }
        }
    }
}

/// The auto formation's selection (see [`auto_arrange_around`]): the candidates that fight, in
/// the order they were taken.
fn arrange_select(cands: &[Candidate], slots: i32, ordinary: i32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by(|&x, &y| {
        let (a, b) = (&cands[x], &cands[y]);
        a.pick_order.cmp(&b.pick_order).then(b.healthy.cmp(&a.healthy)).then(b.weight().cmp(&a.weight())).then(x.cmp(&y))
    });
    let (mut used, mut non_river) = (0, 0);
    let mut chosen: Vec<usize> = Vec::new();
    let mut first: Vec<usize> = Vec::new();
    let mut rest: Vec<usize> = Vec::new();
    for i in order {
        if !first.iter().any(|&j| cands[j].pick_order == cands[i].pick_order) {
            first.push(i);
        } else {
            rest.push(i);
        }
    }
    for i in first.into_iter().chain(rest) {
        let c = &cands[i];
        let n = c.places(slots);
        if used + n <= slots && (c.river || non_river + n <= ordinary) {
            chosen.push(i);
            used += n;
            if !c.river {
                non_river += n;
            }
        }
    }
    chosen
}
