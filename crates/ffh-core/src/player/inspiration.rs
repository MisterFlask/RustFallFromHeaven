//! Inspiration (this game's own rule, not FFH2's; docs/PORTING.md, "Inspiration"). It replaced the
//! research paths (doctrines): a commitment made on turn 1 that decided a civilization's research
//! for the rest of the game.
//!
//! The game is cut into windows: the first opens `INSPIRATION_FIRST_TURN` turns into the game, and
//! each lasts `INSPIRATION_WINDOW_TURNS` (both scaled to the game speed). When a window opens, each
//! civilization draws its own `INSPIRATION_COUNT` Inspired techs with the game's random numbers.
//! Until the next window, an Inspired tech and every unknown tech still needed to reach it (its
//! chain) research `INSPIRATION_PERCENT` percent faster. A tech whose alternative prerequisites
//! (`prereq_or_techs`) are all unknown has all of them in its chain; once one is known, the
//! others leave the chain. Research done is kept when the window closes.
//!
//! What can be drawn: a tech the team does not know and the player can ever research, that neither
//! founds a religion nor needs a state religion and has no such tech in its chain (the religions
//! stay a race of their own), and that was not Inspired in the window before. The draw prefers
//! techs whose chain costs what the player's commerce researches in a share of the window
//! (`INSPIRATION_BAND_MIN_PERCENT`..`INSPIRATION_BAND_MAX_PERCENT` of its turns, at the Inspired
//! rate), so every draw offers sprints of a similar size: a deep tech when its prerequisites are
//! known, a shallow one otherwise. Two techs drawn together share no direct prerequisite, and
//! their chains share no tech (so neither is a prerequisite of the other).

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// How many turns of commerce history the draw's size is measured on: total commerce
/// (`economy_history`, every commerce before the sliders split it), so the sliders of the turn of
/// the draw do not change what is drawn.
const COMMERCE_TURNS: i32 = 10;

impl Game {
    /// The window open at game turn `turn` (0 the first), or `None` before the first.
    pub fn inspiration_window_at(&self, turn: i32) -> Option<i32> {
        let elapsed = turn - self.start_turn;
        let first = crate::crusade::speed_turns(self, self.d.defines.inspiration_first_turn);
        let window = crate::crusade::speed_turns(self, self.d.defines.inspiration_window_turns);
        (elapsed >= first).then(|| (elapsed - first) / window)
    }

    /// The game turn window `w` opens (a draw happens at the start of each player's turn then).
    pub fn inspiration_window_start(&self, w: i32) -> i32 {
        let first = crate::crusade::speed_turns(self, self.d.defines.inspiration_first_turn);
        let window = crate::crusade::speed_turns(self, self.d.defines.inspiration_window_turns);
        self.start_turn + first + w * window
    }

    /// The game turn of `p`'s next draw: when the window after the current one opens (the first
    /// window's, before it).
    pub fn player_inspiration_next_turn(&self, _p: PlayerId) -> i32 {
        match self.inspiration_window_at(self.game_turn()) {
            Some(w) => self.inspiration_window_start(w + 1),
            None => self.inspiration_window_start(0),
        }
    }

    /// Whether `p` draws Inspired techs: a living civilization (not the barbarians) with a city, and
    /// not a Dominion, whose research is its master's.
    fn player_draws_inspiration(&self, p: PlayerId) -> bool {
        let pl = &self.players[p];
        pl.alive && !self.player_is_dominion(p) && !self.player_is_barbarian(p) && self.player_get_civilization_type(p).is_some() && !pl.cities.is_empty()
    }

    /// At the start of `p`'s turn: when a window has opened since its last draw, the Inspired
    /// techs of the window before become the ones it cannot draw again, and it draws new ones.
    pub fn player_do_inspiration(&mut self, p: PlayerId) {
        let Some(w) = self.inspiration_window_at(self.game_turn()) else {
            return;
        };
        if self.players[p].inspired_window >= w {
            return;
        }
        let before = std::mem::take(&mut self.players[p].inspired);
        self.players[p].inspired_window = w;
        self.players[p].inspired_before = before;
        if !self.player_draws_inspiration(p) {
            return;
        }
        let drawn = self.player_draw_inspiration(p);
        self.players[p].inspired = drawn.clone();
        if !drawn.is_empty() {
            let d = self.d;
            let turn = self.game_turn();
            let next = self.player_inspiration_next_turn(p);
            self.log.msg(turn, Some(p), || {
                let names: Vec<&str> = drawn.iter().map(|&t| d.text.name(&d.techs[t].base.description)).collect();
                format!("Inspired techs: {} (until turn {})", names.join(", "), next)
            });
        }
    }

    /// Whether `tech` founds a religion or needs a state religion.
    fn is_religion_tech(&self, tech: TechType) -> bool {
        self.d.techs[tech].prereq_religion.is_some() || self.d.religions.iter().any(|r| r.tech_prereq == Some(tech))
    }

    /// The chain of `target` for `p`'s team: `target` and every unknown tech still needed to reach
    /// it (all of a tech's alternative prerequisites while none is known), in no particular order.
    /// Empty when the team knows `target`.
    pub fn player_inspiration_chain(&self, p: PlayerId, target: TechType) -> Vec<TechType> {
        let d = self.d;
        let team = self.players[p].team;
        let mut seen = vec![false; d.techs.len()];
        let mut out = Vec::new();
        let mut stack = vec![target];
        while let Some(t) = stack.pop() {
            if seen[t.idx()] || self.team_is_has_tech(team, Some(t)) {
                continue;
            }
            seen[t.idx()] = true;
            out.push(t);
            let info = &d.techs[t];
            stack.extend(info.prereq_and_techs.iter().copied());
            if !info.prereq_or_techs.iter().any(|&o| self.team_is_has_tech(team, Some(o))) {
                stack.extend(info.prereq_or_techs.iter().copied());
            }
        }
        out
    }

    /// The research left to reach `target` for `p`'s team: the techs of its chain, counting only
    /// the cheapest way through alternative prerequisites. `None` when the way needs a tech `p` can
    /// never research or a religion's tech.
    fn player_inspiration_cost(&self, p: PlayerId, target: TechType) -> Option<i64> {
        let d = self.d;
        let team = self.players[p].team;
        // The techs of the cheapest way, gathered without double counting a shared prerequisite.
        fn gather(g: &Game, p: PlayerId, team: TeamId, t: TechType, set: &mut Vec<bool>, depth: u32) -> bool {
            if g.team_is_has_tech(team, Some(t)) || set[t.idx()] {
                return true;
            }
            if depth > 40 || !g.player_can_ever_research(p, t) || g.is_religion_tech(t) {
                return false;
            }
            set[t.idx()] = true;
            let info = &g.d.techs[t];
            for &a in &info.prereq_and_techs {
                if !gather(g, p, team, a, set, depth + 1) {
                    return false;
                }
            }
            if !info.prereq_or_techs.is_empty() && !info.prereq_or_techs.iter().any(|&o| g.team_is_has_tech(team, Some(o))) {
                // The alternative whose own way adds the least to what is gathered so far.
                let mut best: Option<(i64, Vec<bool>)> = None;
                for &o in &info.prereq_or_techs {
                    let mut trial = set.clone();
                    if gather(g, p, team, o, &mut trial, depth + 1) {
                        let added: i64 = trial
                            .iter()
                            .zip(set.iter())
                            .enumerate()
                            .filter(|&(_, (&now, &was))| now && !was)
                            .map(|(i, _)| g.team_get_research_left(team, TechType::from_usize(i)).max(0) as i64)
                            .sum();
                        if best.as_ref().map_or(true, |(b, _)| added < *b) {
                            best = Some((added, trial));
                        }
                    }
                }
                match best {
                    Some((_, trial)) => *set = trial,
                    None => return false,
                }
            }
            true
        }
        let mut set = vec![false; d.techs.len()];
        if !gather(self, p, team, target, &mut set, 0) {
            return None;
        }
        // A religion's tech among the alternatives left in the chain (the bonus would reach it).
        if self.player_inspiration_chain(p, target).iter().any(|&t| self.is_religion_tech(t)) {
            return None;
        }
        Some(set.iter().enumerate().filter(|&(_, &on)| on).map(|(i, _)| self.team_get_research_left(team, TechType::from_usize(i)).max(0) as i64).sum())
    }

    /// Whether `p` may draw `tech` this window (before the size of its chain is looked at).
    fn player_inspiration_candidate(&self, p: PlayerId, tech: TechType) -> bool {
        let info = &self.d.techs[tech];
        !info.disable
            && !info.repeat
            && !self.team_is_has_tech(self.players[p].team, Some(tech))
            && self.player_can_ever_research(p, tech)
            && !self.is_religion_tech(tech)
            && !self.players[p].inspired_before.contains(&tech)
    }

    /// The commerce `p` makes a turn, averaged over its last `COMMERCE_TURNS` turns, and the research
    /// its Dominions add now (at least 1).
    fn player_inspiration_commerce(&self, p: PlayerId) -> i64 {
        self.player_inspiration_own_commerce(p) + self.player_dominions_research(p, None).max(0) as i64
    }

    fn player_inspiration_own_commerce(&self, p: PlayerId) -> i64 {
        let turn = self.game_turn();
        let hist = &self.players[p].economy_history;
        let (mut sum, mut n) = (0i64, 0i64);
        for t in (turn - COMMERCE_TURNS)..turn {
            if t >= 0 && (t as usize) < hist.len() {
                sum += hist[t as usize] as i64;
                n += 1;
            }
        }
        if n == 0 {
            return self.player_calculate_total_commerce(p).max(1) as i64;
        }
        (sum / n).max(1)
    }

    /// Draws `p`'s Inspired techs for the window (uses the game's random numbers): the candidates
    /// whose chain fits the band, in random order, each taken when it is compatible with those
    /// taken already; then, while fewer than `INSPIRATION_COUNT`, the others, nearest the band
    /// first.
    pub fn player_draw_inspiration(&mut self, p: PlayerId) -> Vec<TechType> {
        let d = self.d;
        let defs = &d.defines;
        let window = crate::crusade::speed_turns(self, defs.inspiration_window_turns) as i64;
        // Research a turn at the Inspired rate if all commerce went to research.
        let rate = self.player_inspiration_commerce(p) * (100 + defs.inspiration_percent as i64) / 100;
        let lo = rate * window * defs.inspiration_band_min_percent as i64 / 100;
        let hi = rate * window * defs.inspiration_band_max_percent as i64 / 100;
        let mut inside = Vec::new();
        let mut outside = Vec::new();
        for t in d.techs.keys() {
            if !self.player_inspiration_candidate(p, t) {
                continue;
            }
            let Some(cost) = self.player_inspiration_cost(p, t) else {
                continue;
            };
            if cost >= lo && cost <= hi {
                inside.push(t);
            } else {
                // How far from the band, as a ratio (x100) to the nearer edge.
                let off = if cost < lo { lo * 100 / cost.max(1) } else { cost * 100 / hi.max(1) };
                outside.push((off, t));
            }
        }
        // Shuffle the band's candidates (Fisher-Yates on the game's random numbers).
        for i in (1..inside.len()).rev() {
            let j = self.soren_rand_num(i as i32 + 1, "Inspiration") as usize;
            inside.swap(i, j);
        }
        outside.sort();
        let want = defs.inspiration_count.max(0) as usize;
        let mut picked: Vec<TechType> = Vec::new();
        let mut chains: Vec<Vec<TechType>> = Vec::new();
        for t in inside.into_iter().chain(outside.into_iter().map(|(_, t)| t)) {
            if picked.len() >= want {
                break;
            }
            let info = &d.techs[t];
            let direct: Vec<TechType> = info.prereq_and_techs.iter().chain(info.prereq_or_techs.iter()).copied().collect();
            let shares_prereq = picked.iter().any(|&q| {
                let qi = &d.techs[q];
                qi.prereq_and_techs.iter().chain(qi.prereq_or_techs.iter()).any(|x| direct.contains(x))
            });
            if shares_prereq {
                continue;
            }
            let chain = self.player_inspiration_chain(p, t);
            if chains.iter().any(|c| c.iter().any(|x| chain.contains(x))) {
                continue;
            }
            picked.push(t);
            chains.push(chain);
        }
        picked
    }

    /// Whether `tech` is in the chain of one of `p`'s Inspired techs (unknown to its team).
    pub fn player_is_inspired(&self, p: PlayerId, tech: TechType) -> bool {
        let pl = &self.players[p];
        !pl.inspired.is_empty()
            && !self.team_is_has_tech(pl.team, Some(tech))
            && pl.inspired.iter().any(|&target| self.player_inspiration_chain(p, target).contains(&tech))
    }

    /// The research-rate bonus (percent) Inspiration gives `p` on `tech`: `INSPIRATION_PERCENT`
    /// when the tech is in an Inspired tech's chain, else 0.
    pub fn player_inspiration_percent(&self, p: PlayerId, tech: TechType) -> i32 {
        if self.player_is_inspired(p, tech) {
            self.d.defines.inspiration_percent
        } else {
            0
        }
    }

    /// The research-rate bonus (percent) player `p` has on `tech`: a unique feature's
    /// (`team_tech_research_bonus_percent`) and Inspiration's, each multiplying the rate.
    pub fn player_tech_research_bonus_percent(&self, p: PlayerId, tech: TechType) -> i32 {
        let feature = self.team_tech_research_bonus_percent(self.players[p].team, tech);
        let inspired = self.player_inspiration_percent(p, tech);
        (100 + feature) * (100 + inspired) / 100 - 100
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::GameSetup;

    /// A duel whose player 0 (the Amurites of Valledia) has founded its capital.
    fn small_world_game() -> Game {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
        setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_AMURITES"));
        setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_VALLEDIA"));
        let mut g = Game::new(d, setup);
        g.autorun = true;
        g.game_init();
        let p = PlayerId(0);
        let site = g
            .map
            .plot_ids()
            .find(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].bonus_type.is_none())
            .expect("a land plot");
        let (x, y) = g.map.xy(site);
        g.player_init_city(p, x, y, true, true);
        g
    }

    fn tech(g: &Game, name: &str) -> TechType {
        g.d.t::<TechType>(name)
    }

    #[test]
    fn an_inspired_tech_and_its_chain_research_faster() {
        let mut g = small_world_game();
        let p = PlayerId(0);
        let sorcery = tech(&g, "TECH_SORCERY");
        let bronze = tech(&g, "TECH_BRONZE_WORKING");
        let ether = tech(&g, "TECH_KNOWLEDGE_OF_THE_ETHER");
        let before = (
            g.player_calculate_research_modifier(p, Some(sorcery)),
            g.player_calculate_research_modifier(p, Some(ether)),
            g.player_calculate_research_modifier(p, Some(bronze)),
        );
        g.players[p].inspired = vec![sorcery];
        let pct = g.d.defines.inspiration_percent;
        assert!(pct > 0);
        assert_eq!(g.player_calculate_research_modifier(p, Some(sorcery)), before.0 * (100 + pct) / 100);
        // Knowledge of the Ether is on the way to Sorcery; Bronze Working is not.
        assert!(g.player_inspiration_chain(p, sorcery).contains(&ether));
        assert_eq!(g.player_calculate_research_modifier(p, Some(ether)), before.1 * (100 + pct) / 100);
        assert_eq!(g.player_calculate_research_modifier(p, Some(bronze)), before.2);
    }

    #[test]
    fn known_alternative_prerequisites_leave_the_chain() {
        let mut g = small_world_game();
        let p = PlayerId(0);
        let team = g.players[p].team;
        let sorcery = tech(&g, "TECH_SORCERY");
        let schools = g.d.techs[sorcery].prereq_or_techs.clone();
        assert!(schools.len() >= 2, "Sorcery has alternative prerequisites");
        let chain = g.player_inspiration_chain(p, sorcery);
        assert!(schools.iter().all(|s| chain.contains(s)), "all alternatives while none is known");
        // Learn one school (and what it needs): the other schools leave the chain.
        let first = schools[0];
        for t in g.player_inspiration_chain(p, first) {
            g.team_set_has_tech(team, t, true, Some(p), false, false);
        }
        let chain = g.player_inspiration_chain(p, sorcery);
        assert!(schools[1..].iter().all(|s| !chain.contains(s)));
        assert!(chain.contains(&sorcery));
    }

    #[test]
    fn a_draw_gives_distinct_compatible_techs_and_none_of_the_last_window() {
        let mut g = small_world_game();
        let p = PlayerId(0);
        let d = g.d;
        for round in 0..4 {
            g.players[p].inspired_window = round - 1;
            let drawn = g.player_draw_inspiration(p);
            assert!(!drawn.is_empty() && drawn.len() <= d.defines.inspiration_count as usize, "{drawn:?}");
            for (i, &a) in drawn.iter().enumerate() {
                assert!(!g.players[p].inspired_before.contains(&a));
                assert!(!g.is_religion_tech(a) && g.player_can_ever_research(p, a));
                let ca = g.player_inspiration_chain(p, a);
                assert!(!ca.iter().any(|&t| g.is_religion_tech(t)));
                for &b in &drawn[i + 1..] {
                    assert_ne!(a, b);
                    let cb = g.player_inspiration_chain(p, b);
                    assert!(!ca.iter().any(|x| cb.contains(x)), "chains overlap");
                    let pre = |t: TechType| d.techs[t].prereq_and_techs.iter().chain(d.techs[t].prereq_or_techs.iter()).copied().collect::<Vec<_>>();
                    assert!(!pre(a).iter().any(|x| pre(b).contains(x)), "a shared direct prerequisite");
                }
            }
            g.players[p].inspired_before = drawn;
        }
    }

    #[test]
    fn windows_open_on_schedule_and_each_draws_once() {
        let mut g = small_world_game();
        let p = PlayerId(0);
        let start = g.inspiration_window_start(0);
        assert!(start > g.start_turn);
        assert_eq!(g.inspiration_window_at(start - 1), None);
        assert_eq!(g.inspiration_window_at(start), Some(0));
        assert_eq!(g.inspiration_window_at(g.inspiration_window_start(1)), Some(1));
        g.setup.game_turn = start;
        g.player_do_inspiration(p);
        let first = g.players[p].inspired.clone();
        assert!(!first.is_empty());
        assert_eq!(g.players[p].inspired_window, 0);
        // The same window: no second draw.
        g.player_do_inspiration(p);
        assert_eq!(g.players[p].inspired, first);
        // The next window: the first draw's techs cannot come again.
        g.setup.game_turn = g.inspiration_window_start(1);
        g.player_do_inspiration(p);
        assert_eq!(g.players[p].inspired_before, first);
        assert!(g.players[p].inspired.iter().all(|t| !first.contains(t)));
        // The barbarians draw nothing.
        let barb = g.barbarian_player();
        g.player_do_inspiration(barb);
        assert!(g.players[barb].inspired.is_empty());
    }
}
