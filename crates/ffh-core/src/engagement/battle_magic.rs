//! The battle magic of the great-person deck's battle cards on `Game` (docs/CARDS.md, the battle
//! magic batch; the resolver's side is `formation/magic.rs`): what a unit's type and promotions
//! (`ffh_data::BattleMagic`) and its battle spells make of its fighter, the pairs that need it,
//! the battle's illusions, and the post-battle steps of Contingency.
//!
//! - **The fighter** ([`Game::engage_fighter_magic`]): an Evoker's damage spells deal more (the
//!   magic bolt and Wonder's damage outcomes too; Wonder's other outcomes go with its charms and
//!   heals), a Battlemage's hit with its pattern; a Spellsword casts its strike spell; the
//!   Abjurer's wards, a presence (Gravity Well, the Whisperer), the Halo, a Spellbreaker's
//!   dispel and what a unit with dispellable promotions loses to it; Contingency's opening cast
//!   (a defender only: "when my stack is attacked") and its recall (only with a capital to go
//!   to); the illusions a caster casts.
//! - **The set-up** ([`Game::engage_magic_setup`]): a familiar guards the caster it is bound to
//!   (its `summoner`) when both fight on one side; a side facing a Whisperer gets its same-side
//!   pairs (the maddened unit hits its own side); a hitter's damage against summons (a unit with a
//!   duration) is in its pairs.
//! - **The battle** ([`super::engage::Setup::battle`]): the illusions are fighters of the
//!   formation only, after the set-up's (their map entries are past its fighters).
//! - **After the battle** ([`Game::engage_magic_after`], in the post-battle steps where withdrawn
//!   defenders flee): a recalled unit (Contingency's recall: it left the battle in place of a
//!   killing hit) goes to its owner's capital with 1 HP; a defender's opening cast and a recall
//!   use their promotion up.

use ffh_data::*;

use super::arrange::Place;
use super::engage::{damage_from_hp, Eng, Fought, Setup};
use super::formation::{Bare, Fighter, IllusionSpell, Pair, Side, Spell, WonderOutcome};
use super::stats::{magic_spell, HitCtx, POINT_PER_FLAT};
use crate::game::Game;
use crate::ids::*;
use crate::unit::{CombatTerms, POINT_PER_PERCENT};

impl Game {
    /// Unit `u`'s battle magic: its type's and its promotions' (`GameData::unit_battle_magic`).
    pub fn unit_battle_magic(&self, u: UnitId) -> BattleMagic {
        let unit = &self.units[u];
        self.d.unit_battle_magic(unit.unit_type, |p| unit.has_promotion[p])
    }

    /// Unit `u`'s battle magic on its fighter `f` of side `side` (module comment).
    pub(crate) fn engage_fighter_magic(&self, u: UnitId, side: Side, f: &mut Fighter, ctx: &HitCtx) {
        let m = self.unit_battle_magic(u);
        let casts = f.actions.iter().any(|r| r.kind == ActionKind::Spell);
        // Spellsword: its strike spell, with half its attack as its magic (`engage_magic_x100`).
        if let Some(s) = m.strike_spell {
            let si = &self.d.spells[s];
            f.spell = Spell::battle(s.idx() as u32, si.battle_power_or_default(), si.battle_pattern);
            f.magic.strike_spell = true;
        }
        // Evoker, Battlemage: their damage spells' power and pattern, Wonder's damage outcomes too.
        magic_spell(&m, &mut f.spell);
        for (_, o) in f.wonder.iter_mut() {
            if let WonderOutcome::Damage(sp) = o {
                magic_spell(&m, sp);
            }
        }
        // An Evoker casts no charm, hex or heal (its battle spells have none:
        // `GameData::engage_battle_spells`), nor Wonder's other outcomes.
        if m.damage_only {
            f.wonder.retain(|(_, o)| matches!(o, WonderOutcome::Damage(_)));
        }
        f.magic.hex_ward = m.hex_ward;
        f.magic.end_charms = m.end_charms;
        f.magic.presence = m.presence;
        f.magic.revive = m.revive;
        f.magic.dispel = m.dispel;
        f.magic.damage_vs_summons = m.damage_vs_summons;
        f.magic.opening_cast = m.opening_cast && side == Side::Defender && casts;
        f.magic.recall = m.death_recall && self.player_get_capital_city(self.units[u].owner).is_some();
        f.magic.bare = self.engage_bare(u, side, ctx);
        if casts {
            if let Some(s) = self.unit_engage_battle_spells(u).illusions {
                if let Some(i) = self.d.spells[s].battle_illusions {
                    f.magic.illusions = Some(IllusionSpell { id: s.idx() as u32, count: i.count, hp: i.hp });
                }
            }
        }
    }

    /// What unit `u` (on side `side` of `ctx`) loses while dispelled (Spellbreaker): its A, Dv
    /// and magic defence against nobody in particular without its dispellable promotions' attack,
    /// defence, magic defence (points and percentages) and typed strength, in percent of them with
    /// those promotions, and their speed. `None` without one.
    fn engage_bare(&self, u: UnitId, side: Side, ctx: &HitCtx) -> Option<Bare> {
        let d = self.d;
        let unit = &self.units[u];
        let held: Vec<PromotionType> = d.promotions.keys().filter(|&p| unit.has_promotion[p] && d.promotions[p].dispellable).collect();
        if held.is_empty() {
            return None;
        }
        let sum = |f: &dyn Fn(&PromotionInfo) -> i32| held.iter().map(|&p| f(&d.promotions[p])).sum::<i32>();
        let stat = |s: StatType| (sum(&|i| i.stat_changes[s.idx()].flat), sum(&|i| i.stat_changes[s.idx()].percent));
        let typed = sum(&|i| i.damage_type_attack.iter().sum::<i32>());
        // (Points, typed ones too, are `POINT_PER_FLAT` in a base x100: `engage_base_x100`.)
        let pct = |with: i32, without: i32| (without.max(1) as i64 * 100 / with.max(1) as i64) as i32;
        let (fa, pa) = stat(StatType::Attack);
        let (fd, pd) = stat(StatType::Defense);
        let (fm, pm) = stat(StatType::MagicDefense);
        let a = self.engage_combat_terms(u, None, ctx, side, true, &mut crate::unit::TermLog::none());
        let dv = self.engage_combat_terms(u, None, ctx, side, false, &mut crate::unit::TermLog::none());
        let a_bare = CombatTerms { base: a.base - (fa + typed) * POINT_PER_FLAT, modifier: a.modifier - pa, ..a }.strength();
        let dv_bare = CombatTerms { base: dv.base - (fd + typed) * POINT_PER_FLAT, modifier: dv.modifier - pd, ..dv }.strength();
        let md_with = self.engage_magic_x100(u, false);
        let md_bare = md_with - fm * POINT_PER_FLAT - pm * POINT_PER_PERCENT;
        Some(Bare {
            a_pct: pct(a.strength(), a_bare),
            dv_pct: pct(dv.strength(), dv_bare),
            md_pct: pct(md_with, md_bare),
            speed: -stat(StatType::Speed).0.max(0),
        })
    }

    /// The set-up's battle magic (module comment) on its fighters `fighters` and pairs `pairs`
    /// (`n * n`) of the committed `units` (by set-up index, the attacker's first), each on its
    /// side.
    pub(crate) fn engage_magic_setup(&self, units: &[UnitId], sides: &[Side], fighters: &mut [Fighter], pairs: &mut [Pair], ctx: &HitCtx) {
        let n = fighters.len();
        let nu = units.len();
        // A familiar guards the caster it is bound to, on its side.
        for i in 0..nu {
            if !self.d.units[self.units[units[i]].unit_type].magic.familiar {
                continue;
            }
            let Some(c) = self.units[units[i]].summoner else { continue };
            if let Some(j) = (0..nu).find(|&j| units[j] == c && sides[j] == sides[i]) {
                fighters[i].magic.guards = Some(j as u16);
            }
        }
        // A side facing a Whisperer: its same-side pairs (the maddened one hits its own side).
        for side in [Side::Attacker, Side::Defender] {
            let faces = (0..nu).any(|i| sides[i] != side && fighters[i].magic.presence == Some(Presence::Madness));
            // (A Crazed unit's too: its attacks may go at its own side.)
            for h in (0..nu).filter(|&h| sides[h] == side && (faces || self.unit_battle_kit(units[h]).wild > 0)) {
                for t in (0..nu).filter(|&t| t != h && sides[t] == side) {
                    pairs[h * n + t] = self.engage_hit_on(units[h], units[t], side, side, ctx);
                }
            }
        }
        // Damage against summons (a unit with a duration).
        for h in 0..nu {
            let more = fighters[h].magic.damage_vs_summons;
            if more == 0 {
                continue;
            }
            for t in 0..nu {
                if sides[t] != sides[h] && self.units[units[t]].duration > 0 {
                    let p = &mut pairs[h * n + t];
                    p.pct = (p.pct as i64 * (100 + more).max(0) as i64 / 100) as i32;
                }
            }
        }
    }

    /// After the battle (module comment), where withdrawn defenders flee: recalled units go to
    /// their capital with 1 HP and lose their recall; defenders that fought lose their opening
    /// cast.
    pub(crate) fn engage_magic_after(&mut self, e: &Eng, r: &Fought) {
        let d = self.d;
        let turn = self.game_turn();
        for i in 0..e.units.len() {
            let u = e.units[i];
            if !self.units.contains(u) || self.unit_is_dead(u) {
                continue;
            }
            let fm = &e.setup.fighters[i].magic;
            let (recalled, opened) = (fm.recall && r.withdrew(i), fm.opening_cast && !e.sat_out[i]);
            if recalled {
                let owner = self.units[u].owner;
                if let Some(cap) = self.player_get_capital_city(owner) {
                    let (x, y) = (self.cities[cap].x, self.cities[cap].y);
                    self.unit_join_group(u, None, true);
                    self.unit_set_xy(u, x, y, false);
                    let max = self.unit_engage_max_hp(u);
                    self.unit_set_damage(u, damage_from_hp(100, max), None);
                    let name = d.text.name(&d.units[self.units[u].unit_type].base.description).to_string();
                    self.log.msg(turn, Some(owner), || format!("{name} escapes death and returns to the capital"));
                }
            }
            for p in d.promotions.keys() {
                if !self.units.contains(u) || !self.units[u].has_promotion[p] {
                    continue;
                }
                let pm = &d.promotions[p].magic;
                if (recalled && pm.death_recall) || (opened && pm.opening_cast) {
                    self.unit_set_has_promotion(u, p, false);
                    if self.units.contains(u) {
                        self.units[u].wonder_promotion_spent = true;
                    }
                }
            }
        }
    }

    /// The auto formation's familiars in their casters' lanes: a familiar whose bound caster
    /// (its `summoner`) is in `out` and shares no lane with it moves to a free cell of the
    /// caster's lane, in its own rank order; it stays where it is when there is none.
    pub(crate) fn engage_familiar_places(&self, out: &mut [Place], lanes: u8) {
        for k in 0..out.len() {
            let u = out[k].unit;
            if !self.d.units[self.units[u].unit_type].magic.familiar {
                continue;
            }
            let Some(c) = self.units[u].summoner.and_then(|c| out.iter().find(|p| p.unit == c).copied()) else { continue };
            let c_lanes = c.lane..=c.lane + self.unit_engage_large(c.unit) as u8;
            if c_lanes.contains(&out[k].lane) || self.unit_engage_large(u) {
                continue;
            }
            let taken = |l: u8, r: u8, out: &[Place]| {
                out.iter().any(|p| p.unit != u && p.row == r && (p.lane..=p.lane + self.unit_engage_large(p.unit) as u8).contains(&l))
            };
            let cell = self.unit_engage_row_order(u).iter().map(|&r| r.min(ffh_data::ROWS - 1) as u8).flat_map(|r| c_lanes.clone().map(move |l| (l, r))).find(|&(l, r)| l < lanes && !taken(l, r, out));
            if let Some((l, r)) = cell {
                out[k].lane = l;
                out[k].row = r;
            }
        }
    }

    /// Whether committed unit `i` of `e` was recalled (Contingency: it left the battle in place of
    /// a killing hit).
    pub(crate) fn engage_recalled(&self, e: &Eng, r: &Fought, i: usize) -> bool {
        e.setup.fighters[i].magic.recall && r.withdrew(i)
    }
}

impl Setup {
    /// Card: the illusions of the battle's fighters (module comment), appended to `fighters` with
    /// their map entries past the set-up's fighters; and the familiars' guards from set-up indices
    /// to the battle's.
    pub(crate) fn battle_magic(&self, fighters: &mut Vec<Fighter>, map: &mut Vec<usize>) -> Vec<usize> {
        for f in fighters.iter_mut() {
            f.magic.guards = f.magic.guards.and_then(|g| map.iter().position(|&m| m == g as usize)).map(|k| k as u16);
        }
        let casters = super::formation::add_illusions(fighters, self.lanes);
        let n = self.fighters.len();
        for j in 0..casters.len() {
            map.push(n + j);
        }
        casters
    }

    /// Card: the battle's pair of fighters `h` and `t` (battle indices; `map` their set-up
    /// indices, the illusions from `base` on, each of caster `casters[t - base]`): an illusion
    /// never hits; one is hit as its caster is, its hitter's damage against summons added.
    pub(crate) fn battle_pair(&self, map: &[usize], casters: &[usize], base: usize, h: usize, t: usize) -> Pair {
        let n = self.fighters.len();
        if h >= base {
            return Pair::default();
        }
        if t >= base {
            let k = casters[t - base];
            let mut p = self.pairs[map[h] * n + map[k]];
            let more = self.fighters[map[h]].magic.damage_vs_summons;
            p.pct = (p.pct as i64 * (100 + more).max(0) as i64 / 100) as i32;
            return p;
        }
        self.pairs[map[h] * n + map[t]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engagement::engage::EngageOrder;
    use crate::engagement::formation::Innate;
    use crate::setup::GameSetup;

    /// Two flat plots side by side, players 0 and 1 at war and knowing every card; `att` units of
    /// player 0 on `from`, `def` units of player 1 on `to`.
    fn world(att: &[&str], def: &[&str]) -> (Game, PlotIdx, PlotIdx, Vec<UnitId>, Vec<UnitId>) {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        g.game_init();
        let flat = |g: &Game, p: PlotIdx| {
            let plot = &g.map.plots[p];
            !g.plot_is_water(p) && !g.plot_is_peak(p) && !g.plot_is_hills(p) && plot.units.is_empty() && plot.owner.is_none() && plot.improvement_type.is_none() && plot.feature_type.is_none()
        };
        let (from, to) = g
            .map
            .plot_ids()
            .filter(|&p| flat(&g, p))
            .find_map(|p| {
                let (x, y) = g.map.xy(p);
                let q = g.map.plot_xy(x + 1, y)?;
                flat(&g, q).then_some((p, q))
            })
            .unwrap();
        let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        g.team_declare_war(t0, t1, false, None);
        for t in [t0, t1] {
            for card in d.techs.keys().filter(|&k| d.techs[k].card.is_some()) {
                g.team_set_has_tech(t, card, true, None, false, false);
            }
        }
        let mut out = [Vec::new(), Vec::new()];
        for (k, (owner, names, at)) in [(PlayerId(0), att, from), (PlayerId(1), def, to)].into_iter().enumerate() {
            let (x, y) = g.map.xy(at);
            // One army a side, its squads sorted into as few as hold them, so up to five of its
            // units fight in one squad (docs/ENGAGEMENTS.md, "Squads"); the units that are no
            // army units (casters, heroes) are made after it and arrive in its squad.
            let types: Vec<UnitType> = names.iter().map(|n| d.t::<UnitType>(n)).collect();
            let mut made: Vec<Option<UnitId>> = vec![None; types.len()];
            for (i, &t) in types.iter().enumerate() {
                if g.unit_type_is_army_unit(t) {
                    made[i] = Some(g.player_init_unit(owner, t, x, y, None, None));
                }
            }
            let army: Vec<UnitId> = made.iter().flatten().copied().collect();
            if !army.is_empty() {
                g.army_form(owner, &army).expect("an army");
                let squads: Vec<SquadId> = g.squad_layouts_at(owner, at).iter().filter_map(|l| l.squad).collect();
                g.squad_auto_sort(owner, &squads).expect("sorted");
            }
            for (i, &t) in types.iter().enumerate() {
                if made[i].is_none() {
                    made[i] = Some(g.player_init_unit(owner, t, x, y, None, None));
                    g.player_army_sync(owner);
                }
            }
            g.player_army_sync(owner);
            out[k] = made.into_iter().flatten().collect();
        }
        let [a, b] = out;
        (g, from, to, a, b)
    }

    fn order(from: PlotIdx, to: PlotIdx) -> EngageOrder {
        EngageOrder { p: PlayerId(0), from, to, launcher: None, squad: None, forced: None, log: Some(true) }
    }

    fn give(g: &mut Game, u: UnitId, names: &[&str]) {
        for n in names {
            let p = g.d.t::<PromotionType>(n);
            g.unit_set_has_promotion(u, p, true);
        }
    }

    /// Dispelled, a Blessed unit loses the 10 holy points (2 ATK and 2 DEF) Bless added.
    #[test]
    fn a_dispelled_blessing_takes_its_own_points_only() {
        let (mut g, from, to, att, _) = world(&["UNIT_AXEMAN"], &["UNIT_WARRIOR"]);
        let axe = att[0];
        give(&mut g, axe, &["PROMOTION_BLESSED"]);
        let ctx = HitCtx::new(from, to);
        let bare = g.engage_bare(axe, Side::Attacker, &ctx).expect("Bless can be dispelled");
        for (s, got) in [(StatType::Attack, bare.a_pct), (StatType::Defense, bare.dv_pct)] {
            let own = crate::engagement::stats::battle_base_x100(g.d, g.units[axe].unit_type, s, &g.units[axe].stat_flat);
            let want = own * 100 / (own + 200);
            assert!((got - want).abs() <= 1, "{s:?}: {got}%, want {want}%");
        }
    }

    /// Dispelled, a city guard keeps the magic defence its city's defence gives it (the entity
    /// audit, F1647): Loyalty gives none.
    #[test]
    fn a_dispelled_guard_keeps_its_citys_share() {
        let (mut g, from, to, _, _) = world(&["UNIT_AXEMAN"], &[]);
        let p1 = PlayerId(1);
        let (x, y) = g.map.xy(to);
        let c = g.player_init_city(p1, x, y, true, true);
        g.city_set_num_real_building(c, g.d.t::<BuildingType>("BUILDING_WALLS"), 1);
        let guard = g.player_init_unit(p1, g.d.t::<UnitType>("UNIT_TOWN_GUARD"), x, y, None, None);
        assert_eq!(g.unit_guard_city(guard), Some(c));
        assert!(g.unit_guard_growth(guard) > 0);
        give(&mut g, guard, &["PROMOTION_LOYALTY"]);
        let bare = g.engage_bare(guard, Side::Defender, &HitCtx::new(from, to)).expect("Loyalty can be dispelled");
        assert_eq!(bare.md_pct, 100);
    }

    /// A maddened unit hits its own side as it hits any unit there (the entity audit, F1658): with
    /// its terrain specialty, but not with the one against enemies.
    #[test]
    fn a_maddened_unit_keeps_its_terrain_specialty() {
        let params = crate::engagement::formation::params_from_defines(&ffh_data::global().defines);
        for (specialty, more) in [("PROMOTION_SPECIALTY_HILLS", 600), ("PROMOTION_SPECIALTY_VETERAN_HUNTER", 0)] {
            let (mut g, from, to, att, def) = world(&["UNIT_AXEMAN", "UNIT_AXEMAN"], &["UNIT_WARRIOR"]);
            g.plot_set_plot_type(to, PlotType::PLOT_HILLS, false);
            g.units[att[1]].level = g.units[att[0]].level + 1;
            let ctx = HitCtx::new(from, to);
            let plain = g.engage_hit(att[0], att[1], Side::Attacker, &ctx).a;
            give(&mut g, att[0], &[specialty]);
            let units = [att[0], att[1], def[0]];
            let sides = [Side::Attacker, Side::Attacker, Side::Defender];
            let mut fighters: Vec<Fighter> = (0..3).map(|i| g.engage_fighter(units[i], sides[i], (i as u8, 0), false, &ctx, &params)).collect();
            fighters[2].magic.presence = Some(Presence::Madness);
            let mut pairs: Vec<Pair> = Vec::new();
            for h in 0..3 {
                for t in 0..3 {
                    pairs.push(g.engage_hit(units[h], units[t], sides[h], &ctx));
                }
            }
            g.engage_magic_setup(&units, &sides, &mut fighters, &mut pairs, &ctx);
            assert_eq!(pairs[1].a, plain + more, "{specialty}");
        }
    }

    /// A Witch Hunter goes for arcane units first and keeps its own type's prey (an Assassin's
    /// disciples); it reaches only the arcane ones in any row.
    #[test]
    fn a_witch_hunter_keeps_its_types_own_prey() {
        let (mut g, from, to, att, _) = world(&["UNIT_ASSASSIN"], &["UNIT_WARRIOR"]);
        let u = att[0];
        give(&mut g, u, &["PROMOTION_ARCHETYPE_WITCH_HUNTER"]);
        let params = crate::engagement::formation::params_from_defines(&g.d.defines);
        let f = g.engage_fighter(u, Side::Attacker, (0, 1), false, &HitCtx::new(from, to), &params);
        let bit = |name: &str| 1u64 << (g.d.t::<UnitCombatType>(name).idx() % 64);
        assert_eq!(f.prefer, bit("UNITCOMBAT_ADEPT") | bit("UNITCOMBAT_DISCIPLE"));
        assert_eq!(f.skills.hunt, bit("UNITCOMBAT_ADEPT"));
    }

    /// An Evoker's damage spell deals +50% and it casts no charm; a Battlemage's sweeps and casts
    /// from the front row as from its best.
    #[test]
    fn an_evoker_hits_harder_and_casts_no_charm() {
        let (mut g, from, to, att, _) = world(&["UNIT_MAGE"], &["UNIT_WARRIOR"]);
        let mage = att[0];
        give(&mut g, mage, &["PROMOTION_FIRE1", "PROMOTION_ENCHANTMENT1"]);
        let ctx = HitCtx::new(from, to);
        let params = crate::engagement::formation::params_from_defines(&g.d.defines);
        let plain = g.engage_fighter(mage, Side::Attacker, (0, 2), false, &ctx, &params);
        assert_eq!(plain.spell.power, 120, "Firebolt");
        assert_eq!(plain.charms.len(), 1, "Keen Edge");
        give(&mut g, mage, &["PROMOTION_EVOKER", "PROMOTION_BATTLEMAGE"]);
        let evoker = g.engage_fighter(mage, Side::Attacker, (0, 2), false, &ctx, &params);
        assert_eq!(evoker.spell.power, 180);
        assert!(evoker.charms.is_empty() && evoker.heal_spell.is_none());
        assert_eq!(evoker.spell.pattern, Some(AttackPattern::Sweep));
        assert_eq!(evoker.actions[0], evoker.actions[2], "from the front as from its best row");
    }

    /// A Spellsword's magic is half its attack, and its spell's damage type meets the target's
    /// resistance.
    #[test]
    fn a_spellswords_magic_is_half_its_attack() {
        let (mut g, _, _, att, def) = world(&["UNIT_AXEMAN"], &["UNIT_WARRIOR"]);
        let axe = att[0];
        give(&mut g, axe, &["PROMOTION_SPELLSWORD_FIREBOLT"]);
        let sheet = g.d.units[g.units[axe].unit_type].battle_stats[0];
        assert_eq!(g.engage_magic_x100(axe, true), sheet * 50 + g.units[axe].stat_pct[StatType::Attack.idx()] * POINT_PER_PERCENT);
        let warrior = def[0];
        let fire = g.unit_get_damage_type_resist(warrior, DamageType::DAMAGE_FIRE);
        assert_eq!(g.engage_spell_pct(axe, Some(warrior)), (100 - fire).max(0));
    }

    /// A Homunculus learns one spell by a promotion, whatever the spell's sphere, and no second;
    /// no other unit takes them.
    #[test]
    fn a_homunculus_learns_one_spell() {
        let (mut g, _, _, att, _) = world(&["UNIT_HOMUNCULUS", "UNIT_ADEPT"], &["UNIT_WARRIOR"]);
        let (h, adept) = (att[0], att[1]);
        let d = g.d;
        let (bolt, shock) = (d.t::<PromotionType>("PROMOTION_HOMUNCULUS_FIREBOLT"), d.t::<PromotionType>("PROMOTION_HOMUNCULUS_SHOCK"));
        assert!(g.unit_can_acquire_promotion(h, bolt) && g.unit_can_acquire_promotion(h, shock));
        assert!(!g.unit_can_acquire_promotion(adept, bolt), "for the Homunculus only");
        g.unit_set_has_promotion(h, bolt, true);
        assert!(!g.unit_can_acquire_promotion(h, shock), "one spell a unit");
        assert_eq!(g.unit_battle_spell(h), Some(d.t::<SpellType>("SPELL_FIREBOLT")), "without Fire I");
    }

    /// The Host Illusionist's illusions fight in the battle's log as fighters of their own and
    /// leave nothing on the map.
    #[test]
    fn illusions_are_the_battles_only() {
        let (mut g, from, to, _, _) = world(&["UNIT_HOST_ILLUSIONIST", "UNIT_AXEMAN", "UNIT_AXEMAN"], &["UNIT_ARCHER", "UNIT_ARCHER", "UNIT_AXEMAN"]);
        let units_before = g.units.len();
        let r = g.engage(order(from, to)).expect("an engagement");
        let log = g.battle_report(r.report).unwrap().log.clone().expect("a log");
        let illusions: Vec<usize> = (0..log.fighters.len()).filter(|&i| log.fighters[i].name == super::super::sink::ILLUSION_NAME).collect();
        assert_eq!(illusions.len(), 4, "four illusions");
        let entered = log.events.iter().any(|e| matches!(e, super::super::report::LogEvent::Action(a) if a.entered.len() == 4 && a.entered.iter().all(|x| illusions.contains(&(x.unit as usize)))));
        assert!(entered, "they enter with the cast");
        assert!(g.units.len() <= units_before, "no unit made");
    }

    /// Contingency's recall: the mage that would fall returns to the capital with 1 HP and loses
    /// the promotion.
    #[test]
    fn a_recalled_mage_returns_to_its_capital() {
        let (mut g, from, to, _, def) = world(&["UNIT_CHAMPION", "UNIT_CHAMPION", "UNIT_CHAMPION", "UNIT_CHAMPION"], &["UNIT_MAGE"]);
        let mage = def[0];
        let d = g.d;
        let (tx, ty) = g.map.xy(to);
        let home = g
            .map
            .plot_ids()
            .find(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].owner.is_none() && g.plot_distance(g.map.xy(q).0, g.map.xy(q).1, tx, ty) > 4)
            .unwrap();
        let (hx, hy) = g.map.xy(home);
        let cap = g.player_init_city(PlayerId(1), hx, hy, false, true);
        assert_eq!(g.player_get_capital_city(PlayerId(1)), Some(cap));
        let recall = d.t::<PromotionType>("PROMOTION_CONTINGENCY_RECALL");
        let contingency = d.t::<TechType>("TECH_CARD_CONTINGENCY");
        let t1 = g.players[PlayerId(1)].team;
        g.team_set_has_tech(t1, contingency, true, Some(PlayerId(1)), false, false);
        // Give the mage both career picks so Wonder promotions would be offered if unspent.
        let primary = d.training_promotions.iter().copied().find(|&p| matches!(d.promotions[p].training, Some(Training::Sphere(..)))).unwrap();
        let secondary = d.training_promotions.iter().copied().find(|&p| matches!(d.promotions[p].training, Some(Training::SecondSphere(..)))).unwrap();
        g.unit_set_has_promotion(mage, primary, true);
        g.unit_set_has_promotion(mage, secondary, true);
        assert!(g.unit_promotion_options(mage).contains(&recall), "Contingency is offered before firing");

        g.unit_set_has_promotion(mage, recall, true);
        g.units[mage].damage = 95;
        let r = g.engage(order(from, to)).expect("an engagement");
        assert!(g.units.contains(mage) && !g.unit_is_dead(mage), "{r:?}");
        assert_eq!(g.unit_plot_opt(mage), Some(home));
        assert!(!g.units[mage].has_promotion[recall]);
        assert!(g.units[mage].wonder_promotion_spent, "Contingency spent its Wonder promotion");
        assert!(g.unit_promotion_options(mage).is_empty(), "cannot re-pick Contingency for free");
        assert_eq!(g.units[mage].damage, damage_from_hp(100, g.unit_engage_max_hp(mage)));

        let loaded = Game::load(d, &g.save()).expect("save/load");
        assert!(loaded.units[mage].wonder_promotion_spent);
        assert!(loaded.unit_promotion_options(mage).is_empty());
    }

    /// A familiar bound to a mage stands in the mage's lane in the auto formation, and guards it.
    #[test]
    fn a_familiar_stands_in_its_casters_lane() {
        let (mut g, from, to, att, _) = world(&["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_MAGE", "UNIT_FAMILIAR"], &["UNIT_WARRIOR"]);
        let (mage, fam) = (att[3], att[4]);
        g.units[fam].summoner = Some(mage);
        let ctx = HitCtx::new(from, to);
        let slots = g.engage_slots(&ctx);
        let f = g.engage_auto_formation(&att, Side::Attacker, &slots, &ctx);
        let place = |u: UnitId| f.iter().find(|p| p.unit == u).copied().expect("placed");
        assert_eq!(place(fam).lane, place(mage).lane, "{f:?}");
        let defenders = g.engage_defenders(to, PlayerId(0), &att, crate::engagement::WarTest::AtWar);
        let setup = g.engage_setup(ctx, slots, f, defenders, &[]).unwrap();
        let (i, j) = (setup.units.iter().position(|&u| u == fam).unwrap(), setup.units.iter().position(|&u| u == mage).unwrap());
        assert_eq!(setup.fighters[i].magic.guards, Some(j as u16));
    }

    /// The innate spell (docs/ENGAGEMENTS.md, "Battle spells") of the units that hold a sphere
    /// but cast nothing, each as made (its free promotions, its religion) and with the named
    /// promotions: the highest tier; within a tier a charm or hex, a damage spell, a heal; then
    /// the lower id. A caster has none.
    #[test]
    fn the_innate_spell_of_each_non_caster() {
        let d = ffh_data::global();
        let cases: &[(&str, &[&str], Option<&str>)] = &[
            ("UNIT_BAMBUR", &[], Some("SPELL_KEEN_EDGE")),
            ("UNIT_VAMPIRE", &[], Some("SPELL_QUICKEN")),
            ("UNIT_PRIEST_OF_WINTER", &[], Some("SPELL_CHILL")),
            ("UNIT_MARDERO", &[], Some("SPELL_CORRODE")),
            ("UNIT_LOKI", &[], Some("SPELL_DAZE")),
            ("UNIT_SUCCUBUS", &[], Some("SPELL_DAZE")),
            ("UNIT_FIREBOW", &[], Some("SPELL_FIREBOLT")),
            ("UNIT_SERAPH", &[], Some("SPELL_FIREBOLT")),
            ("UNIT_RADIANT_GUARD", &[], Some("SPELL_SUNBURST")),
            ("UNIT_RATHA", &[], Some("SPELL_SUNBURST")),
            // A golem built where a Blasting Workshop stands comes with Fire II.
            ("UNIT_IRON_GOLEM", &["PROMOTION_FIRE2"], Some("SPELL_FIREBALL")),
            // Death I raises a permanent Skeleton. It no longer also teaches Grave Touch.
            ("UNIT_DEATH_KNIGHT", &[], None),
            ("UNIT_DRUID", &[], Some("SPELL_THORNLASH")),
            ("UNIT_DEVOUT", &[], Some("SPELL_MEND")),
            ("UNIT_SPHENER", &[], Some("SPELL_MEND")),
            ("UNIT_ARTHENDAIN", &[], Some("SPELL_HEALING_LIGHT")),
            ("UNIT_YVAIN", &[], Some("SPELL_THORNLASH")),
            // The battle-only and map damage spells. Channeling is no part of a line, so Crown of
            // Brilliance is tier 1, as Chalid's Flare and Hold the Line are: the charm goes first.
            ("UNIT_HIGH_PRIEST_OF_THE_EMPYREAN", &[], Some("SPELL_CROWN_OF_BRILLANCE")),
            ("UNIT_CHALID", &[], Some("SPELL_HOLD_THE_LINE")),
            ("UNIT_PRIEST_OF_THE_VEIL", &[], Some("SPELL_RING_OF_FLAMES")),
            ("UNIT_HIGH_PRIEST_OF_THE_VEIL", &[], Some("SPELL_RING_OF_FLAMES")),
            ("UNIT_IRON_GOLEM", &[], None),
            // A ship with Fire II never fights a land battle.
            ("UNIT_ARCANE_BARGE", &[], None),
            ("UNIT_AXEMAN", &[], None),
            // Casters cast with their actions: no innate spell.
            ("UNIT_MAGE", &["PROMOTION_FIRE1", "PROMOTION_ENCHANTMENT1"], None),
        ];
        let mut wrong = Vec::new();
        for &(unit, extra, want) in cases {
            let t = d.t::<UnitType>(unit);
            let info = &d.units[t];
            let has = |p: PromotionType| info.free_promotions[p] || extra.iter().any(|&n| d.t::<PromotionType>(n) == p);
            let magic = crate::engagement::stats::stat_value(d, t, StatType::Magic, 0, 0);
            let rows = crate::engagement::stats::engage_rows_of(d, t, has, info.religion_type, || magic);
            let got = crate::engagement::stats::innate_spell_of(d, t, has, info.religion_type, &rows).map(|s| d.type_name(s));
            if got != want {
                wrong.push(format!("{unit} {extra:?}: {got:?}, want {want:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A Firebow's fighter casts its innate Firebolt at its attack x ENGAGEMENT_INNATE_MAGIC_PERCENT
    /// as its magic (its pair's magic and its card's magic unchanged); a Mage's fighter has no
    /// innate spell and its charm as before.
    #[test]
    fn an_innate_casts_at_its_attack_as_magic() {
        let (mut g, from, to, att, def) = world(&["UNIT_FIREBOW", "UNIT_MAGE"], &["UNIT_WARRIOR"]);
        let (bow, mage) = (att[0], att[1]);
        give(&mut g, mage, &["PROMOTION_FIRE1", "PROMOTION_ENCHANTMENT1"]);
        let ctx = HitCtx::new(from, to);
        let params = crate::engagement::formation::params_from_defines(&g.d.defines);
        let d = g.d;
        let firebolt = d.t::<SpellType>("SPELL_FIREBOLT");
        let sheet = d.units[g.units[bow].unit_type].battle_stats[0] * 100 + g.units[bow].stat_flat[StatType::Attack.idx()] * POINT_PER_FLAT + g.units[bow].stat_pct[StatType::Attack.idx()] * POINT_PER_PERCENT;
        let want = sheet * d.defines.engagement_innate_magic_percent / 100;
        assert_eq!(d.defines.engagement_innate_magic_percent, 15);
        assert_eq!(g.engage_innate_magic_x100(bow), want);
        let f = g.engage_fighter(bow, Side::Attacker, (0, 2), false, &ctx, &params);
        let si = &d.spells[firebolt];
        assert_eq!(f.innate, Some(Innate::Damage(Spell::battle(firebolt.idx() as u32, si.battle_power_or_default(), si.battle_pattern).at_magic(want))));
        assert!(f.actions.iter().all(|r| r.kind != ActionKind::Spell), "its rows are its own");
        assert!(f.charms.is_empty() && f.heal_spell.is_none());
        // Its magic everywhere else is its sheet's.
        let unit = &g.units[bow];
        let sheet_magic = crate::engagement::stats::magic_terms_of(d, unit.unit_type, |p| unit.has_promotion[p], &unit.stat_flat, &unit.stat_pct, true).0.strength();
        assert_eq!(g.engage_magic_x100(bow, true), sheet_magic);
        // Fire resistance cuts its innate spell.
        let warrior = def[0];
        let fire = g.unit_get_damage_type_resist(warrior, DamageType::DAMAGE_FIRE);
        assert_eq!(g.engage_spell_pct(bow, Some(warrior)), (100 - fire).max(0));
        // A calculation line for people.
        assert_eq!(g.unit_innate_magic_calc(bow).len(), 1);
        let m = g.engage_fighter(mage, Side::Attacker, (1, 2), false, &ctx, &params);
        assert_eq!((m.innate, m.charms.len()), (None, 1));
    }
}
