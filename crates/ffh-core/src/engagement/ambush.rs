//! Ambush (this game's own rule; docs/ENGAGEMENTS.md, "Ambush"): when a squad with an ambusher in
//! it attacks outside a city, two random units of the defending squad, its summons included, have
//! swapped places as the battle starts, whatever row their actions want. A large unit swaps only
//! with another. Only the attacker ambushes; a missile's strike never does.
//!
//! The swap is part of each battle, not of the set-up: the real fight draws it from the game's
//! RNG before the battle log is begun (so the log shows the places the units fought in), and every
//! sampled battle of a forecast draws its own, so the odds are over all the swaps, and tell nobody
//! which it will be.

use super::engage::Setup;
use super::formation::{BattleRng, Side};
use crate::game::Game;
use crate::ids::*;

impl Game {
    /// Whether unit `u` is an ambusher: it holds a promotion with `ambush`.
    pub fn unit_is_ambusher(&self, u: UnitId) -> bool {
        crate::ffh::cards::map_rules::rules(self.d).ambush.iter().any(|&p| self.units[u].has_promotion[p])
    }

    /// Whether an attack on `to` by the units `att` is an ambush: `to` is no city, and one of them is
    /// an ambusher, its player's units all ambush now (`Player::ambush_until`), or the plot is its
    /// player's own land and the player has a building with `ambush_in_own_lands`.
    pub fn engage_is_ambush(&self, att: &[UnitId], to: PlotIdx) -> bool {
        self.map.plots[to].plot_city.is_none()
            && att.iter().any(|&u| {
                let owner = self.units[u].owner;
                self.unit_is_ambusher(u) || self.game_turn() < self.players[owner].ambush_until.0 || self.players[owner].ambush_in_own_lands && self.map.plots[to].owner == Some(owner)
            })
    }
}

impl Setup {
    /// Two defenders swap places (module comment), on `rng`; nothing, and no draw, when the attack
    /// is no ambush or no two can. A fixed fighter keeps its place.
    pub(crate) fn ambush_swap(&mut self, rng: &mut impl BattleRng) {
        if !self.ambush {
            return;
        }
        let who: Vec<usize> = self.of(Side::Defender).filter(|&i| !self.fighters[i].fixed).collect();
        // (A large unit's two cells trade only with another's.)
        let pairs: Vec<(usize, usize)> = who
            .iter()
            .enumerate()
            .flat_map(|(k, &a)| who[k + 1..].iter().map(move |&b| (a, b)))
            .filter(|&(a, b)| self.fighters[a].large == self.fighters[b].large)
            .collect();
        if pairs.is_empty() {
            return;
        }
        let (a, b) = pairs[rng.rand(pairs.len() as i32, "Ambush") as usize];
        self.places.swap(a, b);
        for i in [a, b] {
            (self.fighters[i].lane, self.fighters[i].row) = self.places[i];
        }
    }

    /// This set-up for one battle: itself, or a copy with two defenders swapped when the attack is an
    /// ambush.
    pub(crate) fn for_battle(&self, rng: &mut impl BattleRng) -> std::borrow::Cow<'_, Setup> {
        if !self.ambush {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut s = self.clone();
        s.ambush_swap(rng);
        std::borrow::Cow::Owned(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engagement::pick::WarTest;
    use crate::engagement::stats::HitCtx;
    use crate::rng::Rng;
    use crate::setup::GameSetup;
    use ffh_data::*;

    /// A bare duel world at war: `att` units on one flat plot, `def` on the plot east of it.
    fn world(att: &[&str], def: &[&str]) -> (Game, PlotIdx, PlotIdx) {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        g.game_init();
        let flat = |g: &Game, p: PlotIdx| {
            let plot = &g.map.plots[p];
            !g.plot_is_water(p) && !g.plot_is_peak(p) && !g.plot_is_hills(p) && plot.units.is_empty() && plot.owner.is_none() && plot.feature_type.is_none() && plot.improvement_type.is_none()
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
            .expect("two flat plots");
        let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        g.team_declare_war(t0, t1, false, None);
        // (Room for a full squad on both sides.)
        for t in [t0, t1] {
            for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
                g.team_set_has_tech(t, d.t(tech), true, None, false, false);
            }
        }
        for (p, names, at) in [(PlayerId(0), att, from), (PlayerId(1), def, to)] {
            let (x, y) = g.map.xy(at);
            let units: Vec<UnitId> = names.iter().map(|name| g.player_init_unit(p, d.t::<UnitType>(name), x, y, None, None)).collect();
            g.army_form(p, &units).expect("an army");
        }
        (g, from, to)
    }

    fn setup(g: &Game, from: PlotIdx, to: PlotIdx) -> Setup {
        let ctx = HitCtx::new(from, to);
        let slots = g.engage_slots(&ctx);
        let pool = g.engage_attackers(PlayerId(0), from, to, WarTest::AtWar);
        let att = g.engage_auto_formation(&pool, Side::Attacker, &slots, &ctx);
        let force: Vec<UnitId> = att.iter().map(|p| p.unit).collect();
        let candidates = g.engage_defenders(to, PlayerId(0), &force, WarTest::AtWar);
        g.engage_setup(ctx, slots, att, candidates, &[]).expect("a battle")
    }

    fn give_ambush(g: &mut Game, p: PlayerId) {
        let ambush = g.d.t::<PromotionType>("PROMOTION_AMBUSH");
        // (A unit of the squad: the last made, not the civ's starting units.)
        let u = *g.players[p].units.last().unwrap();
        g.unit_set_has_promotion(u, ambush, true);
    }

    const SQUAD: [&str; 4] = ["UNIT_AXEMAN", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_ARCHER"];

    /// One ambusher in the attacking squad swaps two defenders and nothing else: the formation stays
    /// legal, every pair comes up, and the set-up itself stays as it was.
    #[test]
    fn an_ambush_swaps_two_defenders() {
        let (mut g, from, to) = world(&SQUAD, &SQUAD);
        give_ambush(&mut g, PlayerId(0));
        let s = setup(&g, from, to);
        assert!(s.ambush);
        let mut rng = Rng::new(7);
        let mut seen = std::collections::BTreeSet::new();
        let n = s.of(Side::Defender).count();
        assert!(n >= 3, "{n} defenders");
        for _ in 0..300 {
            let b = s.for_battle(&mut rng);
            for i in s.of(Side::Attacker) {
                assert_eq!(b.places[i], s.places[i]);
            }
            let moved: Vec<usize> = s.of(Side::Defender).filter(|&i| b.places[i] != s.places[i]).collect();
            let &[x, y] = &moved[..] else { panic!("{moved:?}") };
            assert_eq!((b.places[x], b.places[y]), (s.places[y], s.places[x]));
            for i in [x, y] {
                assert_eq!(b.places[i], (b.fighters[i].lane, b.fighters[i].row));
            }
            seen.insert((x, y));
            let (f, _) = b.battle(&b.initial_sat_out(), &b.start_hp());
            assert_eq!(f.validate(), Ok(()));
        }
        assert_eq!(seen.len(), n * (n - 1) / 2);
        assert_eq!(s.places, setup(&g, from, to).places);
    }

    /// A large unit keeps its two cells when no other is there to swap with.
    #[test]
    fn a_large_unit_alone_of_its_size_stays() {
        let (mut g, from, to) = world(&SQUAD, &["UNIT_ABASHI", "UNIT_ARCHER", "UNIT_ARCHER"]);
        give_ambush(&mut g, PlayerId(0));
        let s = setup(&g, from, to);
        assert!(s.ambush);
        let large = s.of(Side::Defender).find(|&i| s.fighters[i].large).expect("a large defender");
        let mut rng = Rng::new(11);
        for _ in 0..300 {
            let b = s.for_battle(&mut rng);
            assert_eq!(b.places[large], s.places[large]);
            let (f, _) = b.battle(&b.initial_sat_out(), &b.start_hp());
            assert_eq!(f.validate(), Ok(()));
        }
    }

    /// An attack on a city is no ambush, whatever gives the attackers theirs.
    #[test]
    fn no_ambush_on_a_city() {
        let (mut g, from, to) = world(&SQUAD, &SQUAD);
        give_ambush(&mut g, PlayerId(0));
        g.players[PlayerId(0)].ambush_until = crate::player::AmbushUntil(g.game_turn() + 3);
        let force = g.map.plots[from].units.clone();
        assert!(g.engage_is_ambush(&force, to));
        let (x, y) = g.map.xy(to);
        g.player_init_city(PlayerId(1), x, y, true, true);
        assert!(!g.engage_is_ambush(&force, to));
    }

    /// No ambusher attacking, or one only among the defenders: no swap and no draw.
    #[test]
    fn only_the_attackers_ambush() {
        let (mut g, from, to) = world(&SQUAD, &SQUAD);
        give_ambush(&mut g, PlayerId(1));
        let mut s = setup(&g, from, to);
        assert!(!s.ambush);
        let before = s.places.clone();
        struct None_;
        impl BattleRng for None_ {
            fn rand(&mut self, _: i32, label: &'static str) -> i32 {
                panic!("drew {label}")
            }
        }
        s.ambush_swap(&mut None_);
        assert_eq!(s.places, before);
    }

    /// The defenders' squad keeps its cells after the battle it was ambushed in.
    #[test]
    fn a_swap_lasts_one_battle() {
        let (mut g, from, to) = world(&SQUAD, &SQUAD);
        give_ambush(&mut g, PlayerId(0));
        assert!(setup(&g, from, to).ambush);
        // (Set by hand: an Auto squad re-forms after its losses.)
        for u in g.map.plots[to].units.clone() {
            let squad = g.units[u].squad.expect("a squad");
            g.squads[squad].hand_set = true;
        }
        let cells = |g: &Game| -> Vec<_> { g.players[PlayerId(1)].units.iter().map(|&u| (u, g.units[u].squad_cell)).collect() };
        let before = cells(&g);
        let order = crate::engagement::engage::EngageOrder { p: PlayerId(0), from, to, launcher: None, squad: None, forced: None, log: Some(true), surprise: false };
        g.engage(order).expect("a battle");
        for (u, c) in cells(&g) {
            assert!(before.contains(&(u, c)), "{u:?} moved to {c:?}");
        }
    }
}
