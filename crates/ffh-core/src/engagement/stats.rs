//! Engagement combat's unit stats (docs/UNIT_STATS.md; plan sections 3 and 4): what a unit does
//! from each row, its battle stats, and its attack A and defence Dv, magic and magic defence per
//! hit.
//!
//! **Rows** ([`Game::unit_engage_rows`]): its type's own (`engage_rows` in units.jsonc), with its
//! rank preference (`engage_row_order`) and its kind, the action of the row it prefers
//! ([`Game::unit_engage_kind`]). A unit that strikes from the row it prefers and holds a promotion
//! with `anti_flank` (Formation) is anti-flanking (Q7). There are no roles (2026-11-06).
//!
//! **Stats** ([`Game::unit_stat`]): the type's sheet (`stats` in units.jsonc) plus the unit's own
//! points (`Unit::stat_flat`) under its own percentage (`Unit::stat_pct`), both from its
//! promotions' `stat_changes` and every change of its strength. HP, speed, accuracy, evasion and
//! crit are read so ([`Game::unit_engage_max_hp`], `_speed`, `_accuracy`, `_evasion`, `_crit`); the
//! damage field stays a percentage of the HP (G3).
//!
//! **A and Dv per hit** ([`Game::engage_hit`], G1, Q1, Q2, Q9). One hit has a hitter and a target.
//! The hitter's A and the target's Dv are its base (its sheet's attack or defence plus its own
//! points, x10, and its typed strength scaled by the opponent's resistances) under one summed
//! percentage modifier: its own percentage and the duel's terms ([`Game::unit_combat_terms`]):
//!
//! | Term | A (the hitter) | Dv (the target) |
//! |---|---|---|
//! | its own percentage (Q1) | its attack's (`stat_pct`) | its defence's |
//! | Homeland (in the owner's borders, where it fights) | yes | yes |
//! | Stigmata (Armageddon counter) | yes | yes |
//! | bonuses against the opponent's promotions, unit combat, domain, animals | its own against the target | its own against the hitter |
//! | unit class | its class attack modifier | its class defence modifier |
//! | the handicap's animal and barbarian modifiers | no | yes: today's duel puts them on one strength of the pair |
//! | the defended plot's own defence (its terrain or feature cover, hills, a fort, the city's buildings and culture, FfH's range defence) and `CITY_BARBARIAN_DEFENSE_MODIFIER` | no | **no** in a formation battle (the ground's rules replace cover); on the defending side against a missile ([`HitCtx::cover`]) |
//! | the unit's own fortification, city defence (`iCityDefense`), hills, feature and terrain defence | on the defending side | on the defending side |
//! | city attack, hills, feature and terrain attack against the defended plot | on the attacking side | on the attacking side |
//! | `AMPHIB_ATTACK_MODIFIER` | on the attacking side only | no |
//! | a city guard's growth with its city's defence (docs/SIEGES.md; its magic defence and max HP too) | no | yes (`CityDefense`; against a missile the plot's own defence holds it) |
//! | the Cairn's `engagement_defense` or a Bastion's `battle_defender_defense` on the defended plot, the larger | no | on the defending side |
//! | `RIVER_ATTACK_MODIFIER` | removed: the river costs slots (Q9) | |
//! | kamikaze, free wins against barbarians | not read (FfH sets neither) | |
//!
//! A unit's bonuses for where it fights count on both its A and its Dv (the owner's rule,
//! 2026-11-05; docs/UNIT_STATS.md): a defender's fortification, city, hills, feature and terrain
//! defence on its hits back too, an attacker's city, hills, feature and terrain attack on the blows
//! it takes too, since in a formation battle both sides hit (they were one-sided, G1, as in the
//! duel). The landing penalty stays on the attacker's A. Every unit of the defending side fights on
//! the defended plot and shares its terms. The plot itself gives Dv
//! nothing (revision 4): a city, a forest or jungle and hills act through the ground's rules of a
//! formation battle (`formation::Ground`) and the slots.
//!
//! A sally into the fields (docs/RAIDS.md; [`HitCtx::fields`]) drops every term of the table that
//! reads the plot or the approach for both sides: fortification, city, hills, feature and terrain
//! terms, the landing penalty and a field work's defence.
//!
//! **Magic per hit** (SPELL): the caster's magic against the target's magic defence, each its
//! sheet's plus its own points, x10, under its own percentage alone (no term of the table), and
//! the target's resistance to the spell's damage type ([`Pair::spell_pct`]).
//!
//! **Against nobody in particular** ([`Game::engage_a_alone`], [`Game::engage_job_defense`]): the
//! same stats against an opponent not known yet: the auto formation's strength, a charge's threat
//! and the view's headline.
//!
//! **Breakdowns** ([`Game::engage_stat`]): a stat with its parts, for the battle log and the
//! preview.

use ffh_data::*;

use super::formation::{Ground, Pair, Params, Side, Spell};
use crate::unit::apply_combat_modifier;
use super::report::{Stat, TermSource};
use crate::game::Game;
use crate::ids::*;
use crate::unit::{term, CombatTerms, TermLog, POINT_PER_PERCENT};

/// Where a hit happens (plan 4.2): what [`Game::engage_hit`] reads besides the two units.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HitCtx {
    /// The defended plot: where every unit of the defending side fights.
    pub to: PlotIdx,
    /// The plot the attack comes from (the amphibious penalty; where the attacking side fights,
    /// for Homeland). `None`: an approach not known (the view's stats): by land, each unit where
    /// it stands.
    pub from: Option<PlotIdx>,
    /// The defended plot's own defence counts in the defenders' Dv (its cover, hills, a fort,
    /// the city's walls and culture, range defence, the city's defence against barbarians): a
    /// missile's strike, which comes from outside the field (Q11, as before formation battles).
    /// A formation battle has none (the ground's rules replace cover).
    pub cover: bool,
    /// A sally into the fields (docs/RAIDS.md, section 5.1): a city's guard on `from` (the city's
    /// plot, next to `to` or not) against raiders on `to`. Open ground whatever the plot is (no
    /// river crossing, no Trench); no unit counts its fortification, city, hills, feature or
    /// terrain terms, attacking or defending, nor the landing penalty or a field work's defence.
    pub fields: bool,
}

impl HitCtx {
    /// An attack from `from` on `to`: a formation battle's.
    pub fn new(from: PlotIdx, to: PlotIdx) -> HitCtx {
        HitCtx { to, from: Some(from), cover: false, fields: false }
    }

    /// A sally of a city's guard from the city's plot `from` against raiders on `to`
    /// ([`HitCtx::fields`]).
    pub fn sally(from: PlotIdx, to: PlotIdx) -> HitCtx {
        HitCtx { fields: true, ..HitCtx::new(from, to) }
    }

    /// A context with no approach known (`from` none): the view's stats.
    pub fn at(to: PlotIdx) -> HitCtx {
        HitCtx { to, from: None, cover: false, fields: false }
    }

    /// A missile's strike from `from` on `to`: the plot's own defence counts.
    pub fn missile(from: PlotIdx, to: PlotIdx) -> HitCtx {
        HitCtx { cover: true, ..HitCtx::new(from, to) }
    }
}

// The per-unit values over a unit type and what a unit holds (its promotions, its own points and
// percentages), so that a unit ([`Game::unit_stat`], [`Game::unit_engage_rows`], ...) and a fresh
// unit of a type (the view's unit card) are computed by the same code.

/// Stat `s` of a unit of type `t` with its own points `flat` under its own percentage `pct`
/// ([`Game::unit_stat`]): the type's sheet plus the points, under the percentage; at least 0 (HP
/// at least 1). A type without a sheet answers 0, and the duel's `MAX_HIT_POINTS` for HP.
pub fn stat_value(d: &GameData, t: UnitType, s: StatType, flat: i32, pct: i32) -> i32 {
    let Some(sheet) = d.units[t].stats else {
        return if s == StatType::Hp { d.defines.max_hit_points } else { 0 };
    };
    let v = apply_combat_modifier(sheet[s.idx()] + flat, pct);
    if s == StatType::Hp {
        v.max(1)
    } else {
        v.max(0)
    }
}

/// What a unit of type `t` holding the promotions `has` accepts, of religion `religion`, does
/// from each row before its extra actions ([`Game::unit_engage_rows`]): its type's `engage_rows`;
/// with magic (`magic`: its Magic stat, asked only when it knows a battle spell) and a battle
/// spell it casts it in place of each attack (`rows_with_battle_spell`; docs/ENGAGEMENTS.md,
/// "Battle spells"), and a Battlemage (`front_caster`) casts from the front row as from its best.
pub fn engage_rows_of(d: &GameData, t: UnitType, has: impl Fn(PromotionType) -> bool, religion: Option<ReligionType>, magic: impl FnOnce() -> i32) -> [RowActions; ROWS] {
    let rows = d.engage_rows(t);
    if d.engage_battle_spells(t, &has, religion).any() && magic() > 0 {
        let mut rows = rows_with_battle_spell(rows);
        // Card: a Battlemage casts from the front row as from its best row (docs/CARDS.md).
        if d.magic_promotions.iter().any(|&p| has(p) && d.promotions[p].magic.front_caster) {
            let best = rows[rows_best_row(&rows)];
            if best.kind == ActionKind::Spell {
                rows[0] = best;
            }
        }
        rows
    } else {
        rows
    }
}

/// What a caster's SPELL actions cast when its damage spell is `attack` (`Game::engage_fighter`):
/// a Wonder (each cast rolls its outcome), a damage spell at its battle power with its pattern,
/// else the magic bolt.
pub fn engage_spell_of(d: &GameData, attack: Option<SpellType>, params: &Params) -> Spell {
    match attack {
        // A Wonder: each cast rolls its outcome (`f.wonder`); never a collateral splash.
        Some(s) if !d.spells[s].battle_wonder.is_empty() => Spell::known(s.idx() as u32),
        Some(s) => {
            let si = &d.spells[s];
            Spell::battle(s.idx() as u32, si.battle_power_or_default(), si.battle_pattern)
        }
        None => Spell::bolt(params),
    }
}

/// What the battle magic `m` of its caster makes of a damage spell `sp`, the magic bolt included
/// (docs/CARDS.md): an Evoker's deals more, a Battlemage's hits with its pattern in place of the
/// spell's own and of a splash. Not an innate cast's. The battle and the unit card both read it.
pub fn magic_spell(m: &BattleMagic, sp: &mut Spell) {
    sp.power = sp.power * (100 + m.spell_power).max(0) / 100;
    if let Some(p) = m.spell_pattern {
        sp.pattern = Some(p);
        sp.splash = false;
    }
}

/// Centi-points for each point of a promotion's `flat` change of a battle stat: +10 is +2 points.
pub const POINT_PER_FLAT: i32 = 20;
/// Centi-points of attack for each percent of a matchup (`damage_vs`, `resist_vs`, ...): +30% is +6.
pub const MATCHUP_PER_PERCENT: i32 = 20;

/// The attack x100 of a hitter that has a strength (x100) and no battle stats, a ship or an
/// aircraft: 10 + 20 x sqrt(strength / 4), an even unit's blow.
pub fn attack_of_strength_x100(strength: i32) -> i32 {
    1000 + isqrt(strength.max(0) as i64 * 10_000) as i32
}

fn isqrt(n: i64) -> i64 {
    let mut x = (n as f64).sqrt() as i64;
    while x * x > n {
        x -= 1;
    }
    while (x + 1) * (x + 1) <= n {
        x += 1;
    }
    x
}

/// The battle value x100 of stat `s` (attack, defence, magic or magic defence) of type `t` with its
/// own points `flat`, before its percentages.
pub fn battle_base_x100(d: &GameData, t: UnitType, s: StatType, flat: &StatSheet) -> i32 {
    let i = match s {
        StatType::Attack => 0,
        StatType::Defense => 1,
        StatType::Magic => 2,
        _ => 3,
    };
    d.units[t].battle_stats[i] * 100 + flat[s.idx()] * POINT_PER_FLAT
}

/// The attack (`attack`) or defence x100 that `typed` points (x100, less the target's resistance) of
/// attack of the damage types give a unit of type `t`: [`POINT_PER_FLAT`] each. A type with no other
/// attack (a Fireball, a Meteor, a Lightning Elemental) has the attack of a unit of that strength,
/// by the share its target does not resist.
pub fn typed_base_x100(d: &GameData, t: UnitType, typed: i32, attack: bool) -> i32 {
    let info = &d.units[t];
    let own: i32 = info.damage_type_attack.iter().sum();
    if !attack || own <= 0 || info.stats.is_none_or(|s| s[StatType::Attack.idx()] != 0) {
        return typed * POINT_PER_FLAT / 100;
    }
    let (first, more) = (typed.clamp(0, own * 100), (typed - own * 100).max(0));
    (attack_of_strength_x100(own * 10) as i64 * first as i64 / (own as i64 * 100)) as i32 + more * POINT_PER_FLAT / 100
}

/// The magic (`magic`) or magic defence of a unit of type `t` holding the promotions `has`
/// accepts, with its own points `flat` and percentages `pct` (module comment, "Magic per hit"):
/// its sheet's plus its points, x10, under its own percentage; and the stat read (a Spellsword
/// casts with half its attack: docs/CARDS.md).
pub fn magic_terms_of(d: &GameData, t: UnitType, has: impl Fn(PromotionType) -> bool, flat: &StatSheet, pct: &StatSheet, magic: bool) -> (CombatTerms, StatType) {
    let mut s = if magic { StatType::Magic } else { StatType::MagicDefense };
    // Card: a Spellsword casts with half its attack as its magic (docs/CARDS.md).
    let half = magic && d.unit_battle_magic(t, has).strike_spell.is_some();
    if half {
        s = StatType::Attack;
    }
    let base = battle_base_x100(d, t, s, flat);
    let base = if half { base / 2 } else { base };
    // (A percentage gives no magic to a unit that has none.)
    let modifier = if magic && base == 0 { 0 } else { pct[s.idx()] };
    (CombatTerms { base, modifier, points: true }, s)
}

/// The innate spell of a unit of type `t` holding the promotions `has` accepts, of religion
/// `religion`, that does `rows` (its rows with its extra actions; docs/ENGAGEMENTS.md, "Battle
/// spells"): with no SPELL action and no strike spell (the Spellsword's), the one it casts as the
/// battle opens (`GameData::engage_innate_spell`); `None` for a caster, a unit that knows none, or
/// a type that never fights a land battle (`GameData::type_engages_on_land`: a ship).
pub fn innate_spell_of(d: &GameData, t: UnitType, has: impl Fn(PromotionType) -> bool, religion: Option<ReligionType>, rows: &[RowActions; ROWS]) -> Option<SpellType> {
    if !d.type_engages_on_land(t) || rows.iter().any(|r| r.kind == ActionKind::Spell) || d.unit_battle_magic(t, &has).strike_spell.is_some() {
        return None;
    }
    d.engage_innate_spell(t, has, religion)
}

/// The magic of an innate cast (x100 terms) of a unit of type `t` with its own points `flat` and
/// percentages `pct`: its attack (its sheet's plus its points) at `ENGAGEMENT_INNATE_MAGIC_PERCENT`,
/// x10, under its own attack percentage (the shape of the Spellsword's half attack in
/// [`magic_terms_of`]). Only the innate cast reads it.
pub fn innate_magic_terms_of(d: &GameData, t: UnitType, flat: &StatSheet, pct: &StatSheet) -> CombatTerms {
    let s = StatType::Attack;
    let attack = CombatTerms { base: battle_base_x100(d, t, s, flat), modifier: pct[s.idx()], points: true }.strength();
    CombatTerms { base: attack * d.defines.engagement_innate_magic_percent / 100, modifier: 0, points: true }
}

/// [`innate_magic_terms_of`] for people, a line: `MAG: 30 ATK × 15% = 4.5.`
pub fn innate_magic_calc(d: &GameData, t: UnitType, flat: &StatSheet, pct: &StatSheet) -> Vec<String> {
    let s = StatType::Attack;
    let attack = CombatTerms { base: battle_base_x100(d, t, s, flat), modifier: pct[s.idx()], points: true }.strength();
    let magic = innate_magic_terms_of(d, t, flat, pct).strength();
    vec![format!("MAG: {} ATK × {}% = {}.", points_text(attack), d.defines.engagement_innate_magic_percent, points_text(magic))]
}

/// A change of a battle stat x100 in words: "+2", "-0.5".
pub fn points_change(x100: i32) -> String {
    format!("{}{}", if x100 > 0 { "+" } else { "" }, points_text(x100))
}

/// A promotion's change of a battle stat (points and percent) in points, x100.
pub fn change_x100(c: &StatChange) -> i32 {
    c.flat * POINT_PER_FLAT + c.percent * POINT_PER_PERCENT
}

/// A battle stat x100 in words, to a tenth of a point: "30", "4.5".
pub fn points_text(x100: i32) -> String {
    let tenths = (x100.abs() + 5) / 10;
    let sign = if x100 < 0 && tenths > 0 { "-" } else { "" };
    match tenths % 10 {
        0 => format!("{sign}{}", tenths / 10),
        t => format!("{sign}{}.{t}", tenths / 10),
    }
}

impl Game {
    /// Whether unit `u` can take part in a land engagement (`GameData::type_engages_on_land`): a
    /// land or immobile type. Sea and air units never do. Whether it fights is its strength.
    pub fn unit_engages_on_land(&self, u: UnitId) -> bool {
        self.d.type_engages_on_land(self.units[u].unit_type)
    }

    /// Unit `u`'s rank preference: its type's rows in the order the auto formation tries them.
    pub fn unit_engage_row_order(&self, u: UnitId) -> [usize; ROWS] {
        self.d.engage_row_order(self.units[u].unit_type)
    }

    /// Unit `u`'s kind: what its type does from the row it prefers (`GameData::engage_kind`), the
    /// auto formation's order (`formation::kind_pick_order`). Its type's rows, before a battle
    /// spell takes the place of its attacks.
    pub fn unit_engage_kind(&self, u: UnitId) -> ActionKind {
        self.d.engage_kind(self.units[u].unit_type)
    }

    /// A Pikeman intercepts flankers from any role. Formation requires a striker in its
    /// preferred row. Whatever an enemy flanker can reach, such units in
    /// its reach are taken first.
    pub fn unit_engage_anti_flank(&self, u: UnitId) -> bool {
        self.unit_career(u).archetype(self.d) == Some(Archetype::Pikeman)
            || self.unit_engage_kind(u) == ActionKind::Strike && self.units[u].has_promotion.iter_enumerated().any(|(p, &has)| has && self.d.promotions[p].anti_flank)
    }

    /// Unit `u`'s stat `s` in a battle (docs/UNIT_STATS.md): its type's sheet plus its own points,
    /// under its own percentage; at least 0 (HP at least 1). A type without a sheet (it never
    /// fights a land battle) answers 0, and the duel's `MAX_HIT_POINTS` for HP.
    pub fn unit_stat(&self, u: UnitId, s: StatType) -> i32 {
        let unit = &self.units[u];
        stat_value(self.d, unit.unit_type, s, unit.stat_flat[s.idx()], unit.stat_pct[s.idx()])
    }

    /// The unit's maximum HP in an engagement (plan 4.1): its HP stat, +10% for each stack of
    /// Reinforced (Ritual: Upgrade), and for a city guard times (100 + its city's defence) / 100
    /// (docs/SIEGES.md). Its damage (a percentage) carries over proportionally.
    pub fn unit_engage_max_hp(&self, u: UnitId) -> i32 {
        let hp = self.unit_stat(u, StatType::Hp);
        let stacks = self.units[u].reinforced.max(0);
        let grow = self.unit_guard_growth(u);
        if stacks == 0 && grow == 0 {
            return hp;
        }
        (hp as i64 * (100 + 10 * stacks as i64) / 100 * (100 + grow as i64) / 100).min(i32::MAX as i64 / 200) as i32
    }

    // A unit's values in a formation battle (docs/ENGAGEMENTS.md, "Per-unit values"): its stats,
    // and its type's own rows. The
    // resolver's fighters, the auto formation, the preview, the view and the client read these.

    /// Unit `u`'s speed in a formation battle, with the Fey Glamour's in forest.
    pub fn unit_engage_speed(&self, u: UnitId) -> i32 {
        self.unit_stat(u, StatType::Speed) + crate::ffh::cards::new_civs::glamour_speed(self, u)
    }

    /// Unit `u`'s accuracy: its chance to hit with a physical action, before the target's evasion.
    pub fn unit_engage_accuracy(&self, u: UnitId) -> i32 {
        self.unit_stat(u, StatType::Accuracy)
    }

    /// Unit `u`'s evasion: taken off a physical hitter's chance to hit it.
    pub fn unit_engage_evasion(&self, u: UnitId) -> i32 {
        self.unit_stat(u, StatType::Evasion)
    }

    /// Unit `u`'s crit chance on STRIKE, CHARGE, STAB and SHOOT.
    pub fn unit_engage_crit(&self, u: UnitId) -> i32 {
        self.unit_stat(u, StatType::Crit)
    }

    /// What unit `u` does from each row before its extra actions: its type's `engage_rows`; a unit
    /// with magic that knows a battle spell casts it in place of each
    /// attack (`rows_with_battle_spell`; docs/ENGAGEMENTS.md, "Battle spells").
    pub fn unit_engage_rows(&self, u: UnitId) -> [RowActions; ROWS] {
        let unit = &self.units[u];
        engage_rows_of(self.d, unit.unit_type, |p| unit.has_promotion[p], unit.religion, || self.unit_stat(u, StatType::Magic))
    }

    /// Unit `u`'s best row (of [`Self::unit_engage_rows`]: the most actions, the first such).
    pub fn unit_engage_best_row(&self, u: UnitId) -> usize {
        rows_best_row(&self.unit_engage_rows(u))
    }

    /// What unit `u` does from each row in a battle: its rows, with `ENGAGEMENT_EXTRA_ACTIONS`
    /// more in its best row for a type of tier `ENGAGEMENT_EXTRA_ACTION_TIER` or above and for a
    /// hero.
    pub fn unit_engage_actions(&self, u: UnitId) -> [RowActions; ROWS] {
        let extra = i32::from(self.unit_career(u).archetype(self.d) == Some(Archetype::Fusillade));
        rows_with_extra_actions(self.unit_engage_rows(u), self.d.engage_extra_actions(self.units[u].unit_type, self.unit_is_hero(u)) + extra)
    }

    /// Whether unit `u` is a flanker (one of its rows charges): anti-flank units in its reach are
    /// taken first.
    pub fn unit_engage_flanks(&self, u: UnitId) -> bool {
        rows_charge(&self.unit_engage_rows(u))
    }

    /// The battle spell unit `u` knows (`GameData::engage_damage_spell`: the strongest damage or
    /// battle-only spell whose prerequisites it meets, its religion included), whatever its rows.
    pub fn unit_battle_spell(&self, u: UnitId) -> Option<SpellType> {
        self.unit_battle_spells(u).attack
    }

    /// Unit `u`'s battle spells: its damage spell, its heal, its charms and hexes
    /// (`GameData::engage_battle_spells`), whatever its rows.
    pub fn unit_battle_spells(&self, u: UnitId) -> BattleSpells<SpellType> {
        let unit = &self.units[u];
        self.d.engage_battle_spells(unit.unit_type, |p| unit.has_promotion[p], unit.religion)
    }

    /// The spell unit `u` casts with its SPELL actions: its battle spell ([`Self::unit_battle_spell`]);
    /// `None` when it knows none (it casts the magic bolt) or casts nothing (no row of it has SPELL).
    pub fn unit_engage_spell(&self, u: UnitId) -> Option<SpellType> {
        self.unit_engage_battle_spells(u).attack
    }

    /// Unit `u`'s innate spell ([`innate_spell_of`]): the battle spell it casts once as the battle
    /// opens when it casts nothing with its actions; `None` for a caster or a unit that knows none.
    pub fn unit_innate_spell(&self, u: UnitId) -> Option<SpellType> {
        let unit = &self.units[u];
        let sun = self.d.units[unit.unit_type].base.type_ == "UNIT_SOLAR_PRIEST" && self.second_sun(unit.owner);
        innate_spell_of(self.d, unit.unit_type, |p| unit.has_promotion[p] || (sun && self.d.promotions[p].base.type_ == "PROMOTION_SUN2"),
            unit.religion, &self.unit_engage_actions(u))
    }

    /// Unit `u`'s magic in its innate cast, x100 ([`innate_magic_terms_of`]).
    pub fn engage_innate_magic_x100(&self, u: UnitId) -> i32 {
        let unit = &self.units[u];
        innate_magic_terms_of(self.d, unit.unit_type, &unit.stat_flat, &unit.stat_pct).strength()
    }

    /// [`Self::engage_innate_magic_x100`] for people ([`innate_magic_calc`]).
    pub fn unit_innate_magic_calc(&self, u: UnitId) -> Vec<String> {
        let unit = &self.units[u];
        innate_magic_calc(self.d, unit.unit_type, &unit.stat_flat, &unit.stat_pct)
    }

    /// The battle spells unit `u` casts with its SPELL actions ([`Self::unit_battle_spells`]); none
    /// when no row of it has SPELL.
    pub fn unit_engage_battle_spells(&self, u: UnitId) -> BattleSpells<SpellType> {
        if !self.unit_engage_actions(u).iter().any(|r| r.kind == ActionKind::Spell) {
            return BattleSpells::default();
        }
        self.unit_battle_spells(u)
    }

    /// The ground of a formation battle on `ctx.to` (docs/ENGAGEMENTS.md, "The ground"): a city
    /// on it; a forest or jungle (`engagement_forest`); hills; open ground (a flat plot of an
    /// `engagement_open` terrain without a forest or jungle); a marsh (`engagement_mire`); a river
    /// the attacker crosses (from `ctx.from`); the plot's Trench.
    pub fn engage_ground(&self, ctx: &HitCtx) -> Ground {
        // A sally is fought in the fields (docs/RAIDS.md, section 5.1): open ground and nothing
        // else, whatever the raiders' plot is.
        if ctx.fields {
            return Ground { open: true, ..Ground::default() };
        }
        let to = ctx.to;
        let plot = &self.map.plots[to];
        let forest = plot.feature_type.is_some_and(|f| self.d.features[f].engagement_forest);
        let hills = self.plot_is_hills(to);
        let terrain = plot.terrain_type.map(|t| &self.d.terrains[t]);
        Ground {
            city: self.plot_is_city(to, false, None),
            forest,
            hills,
            open: !forest && !hills && terrain.is_some_and(|t| t.engagement_open),
            marsh: terrain.is_some_and(|t| t.engagement_mire),
            crossing: ctx.from.is_some_and(|from| self.plot_is_river_crossing(from, self.direction_xy_plots(from, to))),
            trench_pct: self.engage_arms_attacker_first_round(to).unwrap_or(0),
        }
    }

    /// The A of `hitter` (on side `hitter_side`) against `target` and the Dv of `target` against
    /// `hitter`, x100 (plan 4.2; the module comment's table), and the hitter's magic against the
    /// target's magic defence and resistance: the pair table's entry.
    pub fn engage_hit(&self, hitter: UnitId, target: UnitId, hitter_side: Side, ctx: &HitCtx) -> Pair {
        self.engage_hit_on(hitter, target, hitter_side, hitter_side.other(), ctx)
    }

    /// [`Game::engage_hit`] on a `target` of side `target_side`: the hitter's own side for one a
    /// Whisperer maddens (`battle_magic.rs`).
    pub(super) fn engage_hit_on(&self, hitter: UnitId, target: UnitId, hitter_side: Side, target_side: Side, ctx: &HitCtx) -> Pair {
        let a = self.engage_combat_terms(hitter, Some(target), ctx, hitter_side, true, &mut TermLog::none());
        let dv = self.engage_combat_terms(target, Some(hitter), ctx, target_side, false, &mut TermLog::none());
        let caller = self.units[hitter].summoner.filter(|&i| self.units[hitter].battle_summon && self.units.contains(i));
        let owner = caller.unwrap_or(hitter);
        let primary = self.unit_career(owner).archetype(self.d);
        let mut attack = a.strength();
        let mut magic = self.engage_magic_x100(hitter, true);
        if let Some(c) = caller {
            // The creature supplies the base strength (including mana affinity). The
            // wizard's earned MAG progression applies once, to physical and magical orders.
            let growth = self.unit_career(c).primary.map_or(0, |p| self.d.promotions[p].growth[StatType::Magic.idx()].percent);
            attack += POINT_PER_PERCENT * growth * (self.units[c].level - 1).max(0);
            magic = magic.max(attack);
        }
        let unmake = |value| super::formation::training::effective_defense(primary, value);
        // A matchup is attack (+30% is +6), on spells too.
        let matchup = (self.engage_matchup(hitter, target) + self.specialty_bonus(hitter, target, hitter_side, target_side, ctx)) * MATCHUP_PER_PERCENT;
        // A piercing hit (the Breacher's too) ignores half of the defence.
        let defense = unmake(dv.strength()) / if self.unit_engage_piercing(hitter) { 2 } else { 1 };
        Pair {
            a: (attack + matchup).max(1),
            dv: defense,
            ma: (magic + matchup).max(1),
            md: unmake(self.engage_magic_x100(target, false)),
            spell_pct: self.engage_spell_pct(hitter, Some(target)),
            pct: 100,
        }
    }

    /// What `hitter`'s type and promotions make of its attack against `target`, in percent (5% is
    /// 1 point of attack, [`MATCHUP_PER_PERCENT`]): its `damage_vs` the target's unit combat (and a
    /// large target, or a city guard), less the target's `resist_vs` the hitter's (docs/UNIT_ROLES.md,
    /// L1 and L2).
    pub fn engage_matchup(&self, hitter: UnitId, target: UnitId) -> i32 {
        let ht = &self.d.units[self.units[hitter].unit_type];
        let mut up = self.unit_engage_damage_vs(hitter, self.unit_get_unit_combat_type(target));
        if self.unit_engage_large(target) {
            up += ht.damage_vs_large;
        }
        // Siege engines, the Siege Colossus and Fire Arrows: more damage to city guards
        // (more_cards.rs).
        if self.unit_is_city_guard(target) {
            up += self.unit_damage_vs_guards(hitter);
        }
        let down = self.unit_engage_resist_vs(target, self.unit_get_unit_combat_type(hitter));
        up - down
    }

    /// Unit `u`'s damage against unit combat `c` (percent more; its type's `damage_vs` and its
    /// promotions').
    pub fn unit_engage_damage_vs(&self, u: UnitId, c: Option<UnitCombatType>) -> i32 {
        let Some(c) = c else { return 0 };
        let unit = &self.units[u];
        self.d.units[unit.unit_type].damage_vs[c] + self.d.battle_promotions.iter().copied().filter(|&p| unit.has_promotion[p]).map(|p| self.d.promotions[p].damage_vs[c]).sum::<i32>()
    }

    /// Unit `u`'s resistance to damage from unit combat `c` (percent less; its type's `resist_vs`
    /// and its promotions').
    pub fn unit_engage_resist_vs(&self, u: UnitId, c: Option<UnitCombatType>) -> i32 {
        let Some(c) = c else { return 0 };
        let unit = &self.units[u];
        self.d.units[unit.unit_type].resist_vs[c] + self.d.battle_promotions.iter().copied().filter(|&p| unit.has_promotion[p]).map(|p| self.d.promotions[p].resist_vs[c]).sum::<i32>()
    }

    /// Unit `u`'s hits ignore half of a target's defence and a Bulwark's cover (its type's or a promotion's `armor_piercing`).
    pub fn unit_engage_piercing(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        self.d.units[unit.unit_type].armor_piercing || self.d.battle_promotions.iter().any(|&p| unit.has_promotion[p] && self.d.promotions[p].armor_piercing)
    }

    /// Unit `u`'s hits cannot be withdrawn from (its type's or a promotion's `pursuit`).
    pub fn unit_engage_pursuit(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        self.d.units[unit.unit_type].pursuit || self.d.battle_promotions.iter().any(|&p| unit.has_promotion[p] && self.d.promotions[p].pursuit)
    }

    /// Once per battle unit `u` takes a hit that would kill the ally behind it (a promotion's `bodyguard`).
    pub fn unit_engage_bodyguard(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        self.d.battle_promotions.iter().any(|&p| unit.has_promotion[p] && self.d.promotions[p].bodyguard)
    }

    /// Unit `u`'s magic (`magic`) or magic defence in a battle, x100: its sheet's plus its own
    /// points, x10, under its own percentage (module comment, "Magic per hit").
    pub fn engage_magic_x100(&self, u: UnitId, magic: bool) -> i32 {
        self.engage_magic_terms(u, magic, &mut TermLog::none()).strength()
    }

    /// The percentage of its spells' damage `hitter` deals to `target`: 100 less the target's
    /// resistance to the damage type of the spell it casts (none for the magic bolt), at least 0.
    /// `None`: a target not known yet.
    pub fn engage_spell_pct(&self, hitter: UnitId, target: Option<UnitId>) -> i32 {
        // Card: a Spellsword's strike spell (docs/CARDS.md); a non-caster's innate spell.
        let spell = self.unit_engage_spell(hitter).or_else(|| self.unit_battle_magic(hitter).strike_spell).or_else(|| self.unit_innate_spell(hitter));
        let dt = spell.and_then(|sp| self.d.spells[sp].damage_type);
        match (dt, target) {
            (Some(dt), Some(t)) => (100 - self.unit_get_damage_type_resist(t, dt)).max(0),
            _ => 100,
        }
    }

    fn engage_magic_terms(&self, u: UnitId, magic: bool, log: &mut TermLog) -> CombatTerms {
        log.reset(self, u);
        let unit = &self.units[u];
        let (terms, s) = magic_terms_of(self.d, unit.unit_type, |p| unit.has_promotion[p], &unit.stat_flat, &unit.stat_pct, magic);
        if log.listing() && terms.base != 0 {
            self.engage_own_percent_terms(u, s, terms.modifier, log);
        }
        terms
    }

    /// The percent a city guard's HP grow by (docs/SIEGES.md): its
    /// city's defence ([`Game::city_guard_defense`]); 0 for a unit that is no guard of a city.
    pub fn unit_guard_growth(&self, u: UnitId) -> i32 {
        self.unit_guard_city(u).map_or(0, |c| self.city_guard_defense(c))
    }

    /// Unit `u`'s A on side `side` of the attack `ctx` against nobody in particular (its own
    /// percentage, and on the attacking side its city, terrain and amphibious terms), x100: a
    /// fighter's "most dangerous" and the auto formation's strength.
    pub fn engage_a_alone(&self, u: UnitId, side: Side, ctx: &HitCtx) -> i32 {
        self.engage_combat_terms(u, None, ctx, side, true, &mut TermLog::none()).strength()
    }

    /// Unit `u`'s Dv on side `side` of the attack `ctx` against a hitter with no unit terms (a
    /// ship's shot from the coast: `shore.rs`), x100.
    pub fn engage_dv_alone(&self, u: UnitId, side: Side, ctx: &HitCtx) -> i32 {
        self.engage_combat_terms(u, None, ctx, side, false, &mut TermLog::none()).strength()
    }

    /// A defender's Dv on the defended plot against a hitter not known yet (its own percentage,
    /// fortification, its city and terrain defense), x100: the view's headline.
    pub fn engage_job_defense(&self, u: UnitId, ctx: &HitCtx) -> i32 {
        self.engage_combat_terms(u, None, ctx, Side::Defender, false, &mut TermLog::none()).strength()
    }

    /// A stat with its parts (the battle log's `Stat`): `u`'s A (`attack`) or Dv on side `side`
    /// against `opponent` (`None`: an opponent not known yet, the card's headline). Its terms sum
    /// to the modifier; the own percentage is listed by promotion (the rest as `Own`).
    pub fn engage_stat(&self, u: UnitId, opponent: Option<UnitId>, side: Side, attack: bool, ctx: &HitCtx) -> Stat {
        let mut terms = Vec::new();
        let t = self.engage_combat_terms(u, opponent, ctx, side, attack, &mut TermLog { details: None, terms: Some(&mut terms) });
        Stat { base_x100: t.base, terms, total_x100: t.strength() }
    }

    /// Unit `u`'s magic (`magic`) or magic defence with its parts (the battle log's `Stat`).
    pub fn engage_magic_stat(&self, u: UnitId, magic: bool) -> Stat {
        let mut terms = Vec::new();
        let t = self.engage_magic_terms(u, magic, &mut TermLog { details: None, terms: Some(&mut terms) });
        Stat { base_x100: t.base, terms, total_x100: t.strength() }
    }

    /// The base of the unit's A (`attack`) or Dv, x100 (plan 4.2; docs/UNIT_STATS.md): its sheet's
    /// attack (defence) plus its own points, x10; plus its typed attack points, x10, each type's
    /// scaled by the opponent's resistance to it (Q2). A type without a sheet (it never fights a
    /// land battle): its rating's own part (strength x10, plus its points), x10.
    fn engage_base_x100(&self, u: UnitId, opponent: Option<UnitId>, attack: bool) -> i32 {
        let unit = &self.units[u];
        let s = if attack { StatType::Attack } else { StatType::Defense };
        let own = match self.d.units[unit.unit_type].stats {
            Some(_) => battle_base_x100(self.d, unit.unit_type, s, &unit.stat_flat),
            None if attack => attack_of_strength_x100(self.unit_own_rating(u, s) * 10),
            None => 0,
        };
        // Card: Elemental Forge (docs/CARDS.md): an attack of a damage type is cut by its resistance.
        let own = if attack { self.engage_arms_attack(u, opponent, own) } else { own };
        let mut typed = 0;
        for damage_type in self.d.damages.keys() {
            let points = unit.damage_type_attack[damage_type];
            if points != 0 {
                let resist = opponent.map_or(0, |o| self.unit_get_damage_type_resist(o, damage_type));
                typed += points * (100 - resist);
            }
        }
        // (`typed`: points x100.)
        own + typed_base_x100(self.d, unit.unit_type, typed, attack)
    }

    /// [`StrMode::EngageAttack`] (`attack`) and [`StrMode::EngageDefense`]: the terms of `u`'s
    /// A or Dv on side `side`, `opponent` the target it hits or the hitter that hits it (`None`:
    /// not known yet). The module comment's table.
    pub(crate) fn engage_combat_terms(
        &self,
        u: UnitId,
        opponent: Option<UnitId>,
        ctx: &HitCtx,
        side: Side,
        attack: bool,
        log: &mut TermLog,
    ) -> CombatTerms {
        log.reset(self, u);
        let unit = &self.units[u];
        let base = self.engage_base_x100(u, opponent, attack);
        let mut modifier = 0;

        // The unit's own percentage of its attack or defence (Q1: its promotions' and its strength
        // changes'); Homeland where it fights; Stigmata.
        let stat = if attack { StatType::Attack } else { StatType::Defense };
        let own = unit.stat_pct[stat.idx()];
        let fights_on = match side {
            Side::Attacker => ctx.from.unwrap_or_else(|| self.unit_plot(u)),
            Side::Defender => ctx.to,
        };
        let in_borders = if self.map.plots[fights_on].owner == Some(unit.owner) { unit.combat_percent_in_borders } else { 0 };
        log.set(|det| det.extra_combat_percent = own + in_borders);
        if log.listing() {
            self.engage_own_percent_terms(u, stat, own, log);
        }
        modifier += own;
        if attack {
            // A level's attack counts on each blow, so it is scaled by how many the type strikes.
            let level = self.unit_career(u).primary.map_or(0, |p| self.d.promotions[p].growth[stat.idx()].percent) * (unit.level - 1).max(0);
            modifier += log.push(level * self.d.units[unit.unit_type].battle_stats[4] / 100 - level, || TermSource::Own);
        }
        modifier += log.push(in_borders, || TermSource::InBorders);
        modifier += log.push(self.unit_global_counter_modifier(u), || TermSource::GlobalCounter);

        // Its bonuses for where it fights, on both its A and its Dv (the module comment): an
        // attacker's against the plot it attacks, a defender's own on the defended plot. No river
        // term (Q9: the river costs slots instead). A missile's strike keeps the duel's sides: the
        // attacker's on its A only, the defender's under its cover (below).
        // (A sally: none, either side: docs/RAIDS.md, section 5.1.)
        if side == Side::Attacker && (attack || !ctx.cover) && !ctx.fields {
            let city = match opponent {
                Some(t) => self.plot_is_city(ctx.to, true, Some(self.unit_get_team(t))),
                None => self.plot_is_city(ctx.to, true, None),
            };
            let (plot_terms, terrain_term) = self.combat_attack_plot_terms(u, ctx.to, city, 1, log);
            modifier += plot_terms + terrain_term;
        }
        if side == Side::Defender && attack && !ctx.cover && !ctx.fields {
            modifier += self.engage_own_defense_terms(u, ctx.to, log);
        }
        if attack {
            // The landing penalty, on the attacker's hits only.
            if side == Side::Attacker && !ctx.fields {
                if let Some(from) = ctx.from {
                    modifier += term!(log, amphib_attack_modifier, self.unit_amphib_attack_modifier(u, from, ctx.to), TermSource::Amphibious);
                }
            }
        } else {
            // The handicap's animal and barbarian modifiers on the target only: today's duel puts
            // them on the defender's strength alone (C++ `currCombatStr(NULL, pDefender)` clears
            // the attacker's opponent), so one side of the pair keeps today's ratio.
            if let Some(h) = opponent {
                modifier += self.combat_handicap_terms(u, h, log);
            }
            // The unit's own defensive terms on the defended plot (on its A too, above). The
            // plot's own defence (cover, hills, a fort, the city's walls and culture, range
            // defence) and the city's barbarian defence give Dv nothing in a formation battle: the
            // ground's rules replace them (spec 1.6). Against a missile (`ctx.cover`) they count,
            // as the duel's.
            if side == Side::Defender && ctx.cover {
                let team = self.unit_get_team(u);
                let ignore_building = opponent.is_some_and(|h| self.unit_ignore_building_defense(h));
                modifier += self.combat_plot_defense_terms(u, ctx.to, team, ignore_building, log);
                if let Some(h) = opponent {
                    if self.unit_is_barbarian(h) && self.plot_is_city(ctx.to, true, Some(team)) {
                        let pct = self.d.defines.city_barbarian_defense_modifier;
                        modifier += term!(log, city_barbarian_defense_modifier, pct, TermSource::VsBarbarian);
                    }
                }
            } else if side == Side::Defender && !ctx.fields {
                modifier += self.engage_own_defense_terms(u, ctx.to, log);
                // Card: the Cairn's or the Bastion's defence, on the defender's Dv only
                // (more_cards.rs).
                if let Some((src, pct)) = self.engage_defender_defense(ctx.to, self.unit_get_team(u)) {
                    modifier += log.push(pct, || src);
                }
            }
        }

        // Its bonuses against the opponent: as a hitter its attack bonuses, as a target its
        // defence bonuses.
        if let Some(o) = opponent {
            modifier += self.combat_vs_terms(u, o, !attack, 1, log);
        }

        log.set(|det| {
            det.modifier_total = modifier;
            det.base_combat_str = base / 100;
        });
        CombatTerms { base, modifier, points: true }
    }

    /// The defensive terms that are unit `u`'s own on the defended plot `p` (spec 1.6): its
    /// fortification, its city defence in a city, its hills defence on hills, its feature defence
    /// (else its terrain defence). The duel's `combat_plot_defense_terms` less the plot's defence.
    fn engage_own_defense_terms(&self, u: UnitId, p: PlotIdx, log: &mut TermLog) -> i32 {
        let team = self.unit_get_team(u);
        let mut modifier = term!(log, fortify_modifier, self.unit_fortify_modifier(u), TermSource::Fortify);
        if self.plot_is_city(p, true, Some(team)) {
            modifier += term!(log, city_defense_modifier, self.unit_city_defense_modifier(u), TermSource::UnitCityDefense);
            // Card: the Free City Charter (docs/CARDS.md): the city's own defence for the units in it.
            if let Some(c) = self.map.plots[p].plot_city {
                let pct = self.city_defender_defense(c);
                if pct != 0 {
                    modifier += log.push(pct, || TermSource::CityDefense);
                }
            }
        }
        if self.plot_is_hills(p) {
            modifier += term!(log, hills_defense_modifier, self.unit_hills_defense_modifier(u), TermSource::UnitHillsDefense);
        }
        // Card: Mountaineering (docs/CARDS.md): +50% defence on a peak.
        if self.unit_on_climbed_peak(u, p) {
            if let Some(peak) = crate::ffh::cards::map_rules::rules(self.d).peak_terrain {
                modifier += log.push(crate::ffh::cards::map_rules::PEAK_DEFENSE, || TermSource::Terrain(peak));
            }
        }
        match self.map.plots[p].feature_type {
            Some(feature) => {
                modifier += term!(log, feature_defense_modifier, self.unit_feature_defense_modifier(u, feature), TermSource::UnitFeatureDefense(feature));
            }
            None => {
                if let Some(terrain) = self.map.plots[p].terrain_type {
                    modifier += term!(log, terrain_defense_modifier, self.unit_terrain_defense_modifier(u, terrain), TermSource::UnitTerrainDefense(terrain));
                }
            }
        }
        modifier
    }

    /// The breakdown of the unit's own percentage `total` of stat `s` (Q1): each promotion it
    /// holds with one, the rest (spells, FfH's Python) as `Own`.
    fn engage_own_percent_terms(&self, u: UnitId, s: StatType, total: i32, log: &mut TermLog) {
        let held = &self.units[u].has_promotion;
        let mut rest = total;
        for p in self.d.promotions.keys() {
            if held[p] {
                let promo = &self.d.promotions[p];
                let fixed = promo.stat_changes[s.idx()].percent * self.unit_promotion_stacks(u, p);
                let earned = promo.growth[s.idx()].percent * (self.units[u].level - 1).max(0);
                rest -= log.push(fixed + earned, || TermSource::Promotion(p));
            }
        }
        log.push(rest, || TermSource::Own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::{CombatDetails, StrMode};

    /// The innate magic's math line gives the total it shows, for a negative attack percentage too
    /// (a Diseased unit: the entity audit, F1776).
    #[test]
    fn an_innate_magic_line_adds_up() {
        let d = ffh_data::global();
        let axeman = d.t::<UnitType>("UNIT_AXEMAN");
        let attack = StatType::Attack.idx();
        let line = |own: i32| {
            // (An Axeman's 30 ATK, and 10 flat points: 2 more.)
            let (mut flat, mut pct): (StatSheet, StatSheet) = ([0; StatType::NUM], [0; StatType::NUM]);
            flat[attack] = 10;
            pct[attack] = own;
            innate_magic_calc(d, axeman, &flat, &pct)
        };
        assert_eq!(d.defines.engagement_innate_magic_percent, 15);
        assert_eq!(line(0), ["MAG: 32 ATK × 15% = 4.8."]);
        assert_eq!(line(-30), ["MAG: 29 ATK × 15% = 4.4."]);
        assert_eq!(line(50), ["MAG: 37 ATK × 15% = 5.6."]);
    }

    /// Over many units, opponents and plots (with and without a known approach, a missile's
    /// cover): the breakdown's
    /// parts sum to the modifier and give the pair table's value, and `unit_combat_terms` in the
    /// engagement modes is the same computation.
    #[test]
    fn breakdowns_sum_to_the_stats_on_every_pair() {
        let (g, units, plots) = crate::test_world::world();
        let mut pairs = 0;
        for (i, &h) in units.iter().enumerate() {
            let to = plots[(i * 7) % plots.len()];
            for (from, cover) in [(Some(g.unit_plot(h)), false), (None, false), (Some(g.unit_plot(h)), true)] {
                let ctx = HitCtx { to, from, cover, fields: false };
                for &t in units.iter().skip(i % 5).step_by(5) {
                    if t == h {
                        continue;
                    }
                    for side in [Side::Attacker, Side::Defender] {
                        let pair = g.engage_hit(h, t, side, &ctx);
                        let a = g.engage_stat(h, Some(t), side, true, &ctx);
                        let dv = g.engage_stat(t, Some(h), side.other(), false, &ctx);
                        // The matchup, an Entropy mage's rule and piercing come after the breakdown.
                        let met = super::super::formation::training::effective_defense(g.unit_career(h).archetype(g.d), dv.total_x100) / if g.unit_engage_piercing(h) { 2 } else { 1 };
                        let matchup = (g.engage_matchup(h, t) + g.specialty_bonus(h, t, side, side.other(), &ctx)) * MATCHUP_PER_PERCENT;
                        assert_eq!(((a.total_x100 + matchup).max(1), met), (pair.a, pair.dv));
                        let mut det = CombatDetails::default();
                        let ta = g.unit_combat_terms(h, Some(t), StrMode::EngageAttack { ctx: &ctx, side }, Some(&mut det)).unwrap();
                        assert_eq!(det.modifier_total, ta.modifier);
                        let td = g.unit_combat_terms(t, Some(h), StrMode::EngageDefense { ctx: &ctx, side: side.other() }, None).unwrap();
                        for (stat, terms) in [(&a, ta), (&dv, td)] {
                            assert_eq!((stat.base_x100, stat.total_x100), (terms.base, terms.strength()));
                            assert_eq!(stat.terms.iter().map(|t| t.pct).sum::<i32>(), terms.modifier, "{:?}", stat.terms);
                        }
                        pairs += 1;
                    }
                }
            }
        }
        assert!(pairs > 5000, "{pairs}");
    }
}
