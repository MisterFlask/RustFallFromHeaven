//! When the AI casts a world spell (`bGlobal`, once per completion of its world ritual,
//! docs/CARDS.md; when it builds the ritual: `world_rituals.rs`). Since 2026-11-12 an untargeted
//! world spell takes effect at its ritual's completion and a targeted one is cast as soon as it
//! has a target: the timing below decides when the ritual starts ([`ready_for_ritual`]), and a
//! pending cast is always [`ready`] (Raging Seas' still waits for its moment, a war:
//! `lanun_khazad.rs`).
//! FfH 0.41 wrote this timing into the rules, as AI-only branches of the spells' Python
//! requirements (`if pPlayer.isHuman() == False:` in `CvSpellInterface.py` `req*`); the port
//! dropped them from the rules (docs/PORTING.md, "Changes from FFH2"), so a world spell has the
//! same requirements for every player and the AI decides when. [`ready`] is FfH's condition, the
//! AI's default timing, except for the spells that condition almost never let the AI cast, or let it
//! cast for nothing: `casting::choose_spell` (the
//! end-of-turn spell choice) and the civilizations' held casts (`civs/world_spell.rs`) cast a
//! world spell only once it holds. A civilization can wait longer through its `spell_value`
//! (`civs/`).

use ffh_core::ffh::world_ritual_spells::lanun_khazad::plots_within;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum World {
    Ardor,
    DivineRetribution,
    ForTheHorde,
    IntoTheMist,
    Legends,
    MarchOfTheTrees,
    RagingSeas,
    Rally,
    ReligiousFervor,
    Revelry,
    Sanctuary,
    VeilOfNight,
    Warcry,
}

const NAMES: [(&str, World); 13] = [
    ("SPELL_ARDOR", World::Ardor),
    ("SPELL_DIVINE_RETRIBUTION", World::DivineRetribution),
    ("SPELL_FOR_THE_HORDE", World::ForTheHorde),
    ("SPELL_INTO_THE_MIST", World::IntoTheMist),
    ("SPELL_LEGENDS", World::Legends),
    ("SPELL_MARCH_OF_THE_TREES", World::MarchOfTheTrees),
    ("SPELL_RAGING_SEAS", World::RagingSeas),
    ("SPELL_RALLY", World::Rally),
    ("SPELL_RELIGIOUS_FERVOR", World::ReligiousFervor),
    ("SPELL_REVELRY", World::Revelry),
    ("SPELL_SANCTUARY", World::Sanctuary),
    ("SPELL_VEIL_OF_NIGHT", World::VeilOfNight),
    ("SPELL_WARCRY", World::Warcry),
];

/// Per spell type: the world spell whose timing it has (`None` for the other spells, and for
/// Hyborem's Whisper, which FfH never timed for the AI).
fn table(d: &GameData) -> &'static [Option<World>] {
    static TABLE: std::sync::OnceLock<Vec<Option<World>>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| d.spells.keys().map(|s| NAMES.iter().find(|(n, _)| *n == d.spells[s].base.type_).map(|&(_, w)| w)).collect())
}

/// True once player `p` may cast `spell` by the AI's timing (always, for a spell that is not a
/// timed world spell): [`ready_for_ritual`]'s moment, or a cast already pending; the
/// rules check the rest (`unit_can_cast`).
pub fn ready(g: &Game, p: PlayerId, spell: SpellType) -> bool {
    // A world spell whose cast is pending is cast at once (nothing is held for a moment).
    if g.d.spells[spell].ritual_charge.is_some_and(|r| g.player_world_ritual_pending(p, r)) {
        return true;
    }
    ready_for_ritual(g, p, spell)
}

/// The fighting units of player `p` that `counts` accepts (no city guards: they stay in their
/// cities).
fn fighters(g: &Game, p: PlayerId, counts: impl Fn(UnitId) -> bool) -> i32 {
    g.players[p].units.iter().filter(|&&u| g.units.contains(u) && g.unit_attack_rating(u) > 0 && !g.unit_is_city_guard(u) && counts(u)).count() as i32
}

/// The teams at war with player `p`'s, the barbarians aside.
fn enemies(g: &Game, p: PlayerId) -> impl Iterator<Item = TeamId> + '_ {
    let team = g.players[p].team;
    g.team_ids().filter(move |&t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(team, t))
}

/// Is `p` at war with a civilization? (Not with a crusade's or a horde's Host alone, which has no
/// cities and no fleet and is gone with its war.)
fn civ_war(g: &Game, p: PlayerId) -> bool {
    enemies(g, p).any(|t| !g.team_is_crusade_host(t))
}

/// The units that make a force of ours at an enemy's border, or an enemy's on our land. Ad hoc.
const FORCE: i32 = 4;

/// Does an army of `p` ([`FORCE`] units on a plot) stand in the land of a civilization it is at war with,
/// or within two plots of it? (A raid war closes that land to it.)
fn striking(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    let foes: Vec<TeamId> = enemies(g, p).filter(|&t| !g.team_is_crusade_host(t) && !g.team_in_raid_war(team, t)).collect();
    if foes.is_empty() {
        return false;
    }
    let mut stacks: std::collections::BTreeMap<PlotIdx, i32> = std::collections::BTreeMap::new();
    for &u in &g.players[p].units {
        if g.units.contains(u) && crate::military::is_army_unit(g, u) {
            if let Some(q) = g.unit_plot_opt(u) {
                *stacks.entry(q).or_default() += 1;
            }
        }
    }
    let foreign = |q: PlotIdx| g.map.plots[q].owner.is_some_and(|o| foes.contains(&g.players[o].team));
    stacks.iter().any(|(&q, &n)| n >= FORCE && plots_within(g, q, 2).into_iter().any(foreign))
}

/// Do [`FORCE`] or more fighting units of `p`'s enemies (a Host's too, not the barbarians') that it knows of
/// stand on its land or next to it?
fn invaded(g: &Game, p: PlayerId) -> bool {
    let ours = |q: PlotIdx| g.map.plots[q].owner == Some(p);
    let foes: Vec<TeamId> = enemies(g, p).collect();
    let mut n = 0;
    for o in g.player_ids().filter(|&o| g.players[o].alive && foes.contains(&g.players[o].team)) {
        n += fighters(g, o, |u| {
            g.unit_plot_opt(u).is_some_and(|q| ours(q) || plots_within(g, q, 1).into_iter().any(ours)) && crate::view::known_threat(g, p, u)
        });
        if n >= FORCE {
            return true;
        }
    }
    false
}

/// Is there fighting that a spell for the armies serves now: ours at an enemy's land, or enemies on ours?
fn fighting(g: &Game, p: PlayerId) -> bool {
    striking(g, p) || invaded(g, p)
}

/// The spells whose effect is gone within a few turns, for a fight under way: their ritual is
/// started only when it completes soon (`world_rituals::MOMENT_TURNS`).
pub(crate) fn for_the_moment(g: &Game, spell: SpellType) -> bool {
    matches!(table(g.d)[spell.idx()], Some(World::VeilOfNight | World::MarchOfTheTrees | World::Warcry | World::IntoTheMist))
}

/// Does `spell` defend `p`'s land from enemies that are on it now (March of the Trees, Sanctuary)? Its
/// ritual is then for the peril that holds the others back.
pub(crate) fn defends_now(g: &Game, p: PlayerId, spell: SpellType) -> bool {
    matches!(table(g.d)[spell.idx()], Some(World::MarchOfTheTrees | World::Sanctuary)) && invaded(g, p)
}

/// The Treants March of the Trees would raise for `p`: its Forests and Ancient Forests with no enemy
/// in sight on them.
fn treants(g: &Game, p: PlayerId) -> i32 {
    let forests = [g.d.t::<FeatureType>("FEATURE_FOREST"), g.d.t::<FeatureType>("FEATURE_FOREST_ANCIENT")];
    g.map
        .plot_ids()
        .filter(|&q| g.map.plots[q].owner == Some(p) && g.map.plots[q].feature_type.is_some_and(|f| forests.contains(&f)) && !g.plot_is_visible_enemy_unit(q, p))
        .count() as i32
}

/// Would Divine Retribution (half the health of every demon and undead unit in the world) hurt `p`'s
/// enemies: [`RETRIBUTION_UNITS`] such units or more on the side at war with it (the barbarians aside),
/// with twice the attack of its own team's and of those it shares a vassalage with? Of the enemy's
/// only those it may know of: not hidden, and on land it has seen (docs/AI.md, "Fog of war").
fn retribution_pays(g: &Game, p: PlayerId) -> bool {
    let (demon, undead) = (g.d.t::<PromotionType>("PROMOTION_DEMON"), g.d.t::<PromotionType>("PROMOTION_UNDEAD"));
    let team = g.players[p].team;
    let foes: Vec<TeamId> = enemies(g, p).collect();
    let (mut n, mut theirs, mut ours) = (0, 0i64, 0i64);
    for o in g.player_ids().filter(|&o| g.players[o].alive) {
        let t = g.players[o].team;
        let foe = foes.contains(&t);
        if !foe && t != team && !g.teams[t].vassal[team] && !g.teams[team].vassal[t] {
            continue;
        }
        let known = |u: UnitId| g.unit_plot_opt(u).is_some_and(|q| crate::view::sees_units(g, team, q)) && crate::view::known_threat(g, p, u);
        for &u in &g.players[o].units {
            if g.units.contains(u) && (!foe || known(u)) && g.unit_attack_rating(u) > 0 && g.units[u].race.is_some_and(|r| r == demon || r == undead) {
                let power = crate::view::attack_power(g, u) as i64;
                if foe {
                    n += 1;
                    theirs += power;
                } else {
                    ours += power;
                }
            }
        }
    }
    n >= RETRIBUTION_UNITS && theirs >= 2 * ours
}

/// The fewest enemy demons and undead for Divine Retribution. Ad hoc.
const RETRIBUTION_UNITS: i32 = 10;
/// The fewest Treants for March of the Trees, which costs the elves their grown forests. Ad hoc.
const MARCH_TREANTS: i32 = 10;
/// The fewest fighting units for Into the Mist. Ad hoc.
const MIST_UNITS: i32 = 12;
/// The fewest fighting units without the promotion for Warcry (FfH counted 25 units, workers and all). It wears off a unit
/// at a time.
const WARCRY_UNITS: i32 = 15;

/// True once player `p`'s world spell `spell` has its moment by the AI's timing: when the AI
/// starts the world ritual that brings it.
pub fn ready_for_ritual(g: &Game, p: PlayerId, spell: SpellType) -> bool {
    let Some(w) = table(g.d)[spell.idx()] else { return true };
    let pl = &g.players[p];
    let without = |name: &str| {
        let pr = g.d.t::<PromotionType>(name);
        fighters(g, p, |u| !g.units[u].has_promotion[pr])
    };
    match w {
        World::Ardor => pl.great_people_created >= 5,
        // (This game's spell, `ffh_core::horde`: enough cities to send a squad each.)
        World::ForTheHorde => crate::horde::worth_calling(g, p),
        World::Legends | World::Rally => pl.num_cities() >= 5,
        World::Revelry => pl.total_population >= 25,
        // The moments an expert would pick for the spells FfH's conditions almost never allowed, or
        // allowed when they did nothing (docs/AI.md, "World spells: AI timing").
        // - Raging Seas (a storm the Lanun steer over the sea for 15 turns): at war with a
        //   civilization (where it goes: `lanun_khazad.rs`).
        World::RagingSeas => civ_war(g, p),
        // - Sanctuary (no foreign unit enters the Elohim's land for 30 turns): in any war, a Host's
        //   too, which is fought on that land.
        World::Sanctuary => enemies(g, p).next().is_some(),
        // - March of the Trees (the Ljosalfar's forests rise as Treants for 5 turns): enough
        //   forests, and enemies on their land.
        World::MarchOfTheTrees => invaded(g, p) && treants(g, p) >= MARCH_TREANTS,
        World::DivineRetribution => retribution_pays(g, p),
        // - Veil of Night (every unit of the Svartalfar ambushes, outside cities, for 3 turns): for
        //   a fight under way, not a war still being prepared.
        World::VeilOfNight => fighting(g, p),
        World::Warcry => fighting(g, p) && without("PROMOTION_WARCRY") >= WARCRY_UNITS,
        // - Into the Mist (the Sidar's; `ffh_core::sidar`): their units fade at home anyway, so it is
        //   for the turns they fade abroad: an army at an enemy's land.
        World::IntoTheMist => striking(g, p) && !g.player_in_the_mist(p) && fighters(g, p, |_| true) >= MIST_UNITS,
        // - Religious Fervor (a priest in each of our cities, with experience by the number that have
        //   our state religion): FfH's five cities of the religion, or three that are two thirds of
        //   ours (a small Malakim empire never had five).
        World::ReligiousFervor => g.player_get_state_religion(p).is_some_and(|r| {
            let with = pl.cities.iter().filter(|&&c| g.cities[c].has_religion[r]).count();
            with >= 5 || (with >= 3 && with * 3 >= pl.cities.len() * 2)
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{one_landmass_game_with, remove_guards};

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// Our city in the west, theirs in the east.
    fn neighbours(ours: &str, theirs: &str) -> Game {
        let mut g = one_landmass_game_with(41, &[ours, theirs]);
        g.player_init_city(US, 4, 5, true, true);
        g.player_init_city(THEM, 15, 5, true, true);
        remove_guards(&mut g);
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(a, b, false);
        g
    }

    fn war(g: &mut Game) {
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_declare_war(a, b, false, None);
    }

    fn put(g: &mut Game, p: PlayerId, name: &str, n: i32, x: i32, y: i32) -> Vec<UnitId> {
        let t = g.d.t::<UnitType>(name);
        (0..n).map(|_| g.player_init_unit(p, t, x, y, Some(UnitAIType::UNITAI_ATTACK), None)).collect()
    }

    fn ready(g: &Game, spell: &str) -> bool {
        ready_for_ritual(g, US, g.d.t::<SpellType>(spell))
    }

    /// Three turns of ambushes are for an army at the enemy's border or enemies on our land: not for a
    /// war without either.
    #[test]
    fn the_veil_waits_for_an_army_in_the_field() {
        let mut g = neighbours("CIVILIZATION_SVARTALFAR", "CIVILIZATION_BANNOR");
        let army = put(&mut g, US, "UNIT_WARRIOR", 4, 13, 5);
        assert!(!ready(&g, "SPELL_VEIL_OF_NIGHT"), "at peace");
        war(&mut g);
        for &u in &army {
            g.unit_set_xy(u, 13, 5, false);
        }
        assert!(ready(&g, "SPELL_VEIL_OF_NIGHT"));
        for &u in &army {
            g.unit_set_xy(u, 4, 5, false);
        }
        assert!(!ready(&g, "SPELL_VEIL_OF_NIGHT"), "all at home");
        put(&mut g, THEM, "UNIT_WARRIOR", 4, 5, 5);
        assert!(ready(&g, "SPELL_VEIL_OF_NIGHT"), "invaded");
    }

    /// Units with the promotion already gain nothing from Warcry.
    #[test]
    fn a_blanket_promotion_counts_the_units_without_it() {
        let mut g = neighbours("CIVILIZATION_SIDAR", "CIVILIZATION_BANNOR");
        war(&mut g);
        let units = put(&mut g, US, "UNIT_WARRIOR", 20, 13, 5);
        assert!(ready(&g, "SPELL_WARCRY"));
        let warcry = g.d.t::<PromotionType>("PROMOTION_WARCRY");
        for &u in &units[..6] {
            g.unit_set_has_promotion(u, warcry, true);
        }
        assert!(!ready(&g, "SPELL_WARCRY"));
    }

    /// The mist is for an army at the enemy's border, Hidden or not, and not while it still lasts.
    #[test]
    fn the_mist_waits_for_an_army_abroad() {
        let mut g = neighbours("CIVILIZATION_SIDAR", "CIVILIZATION_BANNOR");
        let mist = "SPELL_INTO_THE_MIST";
        let army = put(&mut g, US, "UNIT_WARRIOR", MIST_UNITS, 13, 5);
        assert!(!ready(&g, mist), "at peace");
        war(&mut g);
        let hidden = g.d.t::<PromotionType>("PROMOTION_HIDDEN");
        for &u in &army {
            g.unit_set_xy(u, 13, 5, false);
            g.unit_set_has_promotion(u, hidden, true);
        }
        assert!(ready(&g, mist));
        g.players[US].sidar.mist_until = g.game_turn() + 1;
        assert!(!ready(&g, mist), "it lasts");
    }

    /// The trees march when there are enough of them and an enemy to march on.
    #[test]
    fn the_trees_march_on_enemies_on_our_land() {
        let mut g = neighbours("CIVILIZATION_LJOSALFAR", "CIVILIZATION_BANNOR");
        let march = "SPELL_MARCH_OF_THE_TREES";
        war(&mut g);
        put(&mut g, THEM, "UNIT_WARRIOR", 4, 5, 5);
        assert!(!ready(&g, march), "no forest");
        let forest = g.d.t::<FeatureType>("FEATURE_FOREST");
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            let (x, y) = g.map.xy(q);
            if (3..=6).contains(&x) && (3..=8).contains(&y) && (x, y) != (4, 5) {
                g.plot_set_owner(q, Some(US), false, false);
                g.plot_set_feature_type(q, Some(forest));
            }
        }
        assert!(ready(&g, march));
        assert!(defends_now(&g, US, g.d.t::<SpellType>(march)));
        for u in g.players[THEM].units.clone() {
            g.unit_set_xy(u, 15, 5, false);
        }
        assert!(!ready(&g, march), "nobody on our land");
    }

    /// Divine Retribution is for a war with demons, not for any war, nor when ours are as many.
    #[test]
    fn retribution_waits_for_demons_at_war_with_us() {
        let mut g = neighbours("CIVILIZATION_MERCURIANS", "CIVILIZATION_BANNOR");
        let spell = "SPELL_DIVINE_RETRIBUTION";
        war(&mut g);
        put(&mut g, THEM, "UNIT_WARRIOR", RETRIBUTION_UNITS, 15, 5);
        assert!(!ready(&g, spell), "no demon among them");
        let demon = g.d.t::<PromotionType>("PROMOTION_DEMON");
        let demons = |g: &mut Game, p: PlayerId, x: i32| {
            for u in put(g, p, "UNIT_WARRIOR", RETRIBUTION_UNITS, x, 5) {
                g.unit_set_has_promotion(u, demon, true);
                g.units[u].race = Some(demon);
            }
        };
        demons(&mut g, THEM, 15);
        assert!(ready(&g, spell));
        // Not for demons we cannot know of: hidden ones, nor any on land we have not seen.
        let (at, team) = (g.map.plot_xy(15, 5).unwrap(), g.players[US].team);
        g.plot_set_revealed(at, team, false, false, None, false);
        assert!(!ready(&g, spell), "unrevealed land");
        g.plot_set_revealed(at, team, true, false, None, false);
        assert!(ready(&g, spell));
        let invisible = g.d.t::<PromotionType>("PROMOTION_INVISIBLE");
        let theirs: Vec<UnitId> = g.players[THEM].units.iter().copied().filter(|&u| g.units[u].race == Some(demon)).collect();
        // (Their own city hides none.)
        for &u in &theirs {
            g.unit_set_xy(u, 15, 8, false);
        }
        assert!(ready(&g, spell));
        for &u in &theirs {
            g.unit_set_has_promotion(u, invisible, true);
        }
        assert!(!ready(&g, spell), "hidden");
        for &u in &theirs {
            g.unit_set_has_promotion(u, invisible, false);
        }
        demons(&mut g, US, 4);
        assert!(!ready(&g, spell), "ours would suffer as much");
    }
}
