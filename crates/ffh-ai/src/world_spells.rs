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
//! AI's default timing, except for the spells that condition almost never let the AI cast
//! ([`expert_moment`]): `casting::choose_spell` (the
//! end-of-turn spell choice) and the civilizations' held casts (`civs/world_spell.rs`) cast a
//! world spell only once it holds. A civilization can wait longer through its `spell_value`
//! (`civs/`).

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
    Worldbreak,
}

const NAMES: [(&str, World); 14] = [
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
    ("SPELL_WORLDBREAK", World::Worldbreak),
];

/// Per spell type: the world spell whose timing it has (`None` for the other spells, and for
/// Hyborem's Whisper, which FfH never timed for the AI).
fn table(d: &GameData) -> &'static [Option<World>] {
    static TABLE: std::sync::OnceLock<Vec<Option<World>>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| d.spells.keys().map(|s| NAMES.iter().find(|(n, _)| *n == d.spells[s].base.type_).map(|&(_, w)| w)).collect())
}

/// True once player `p` may cast `spell` by the AI's timing (always, for a spell that is not a
/// timed world spell). These are FfH 0.41's AI-only requirements, condition for condition; the
/// rules check the rest (`unit_can_cast`).
pub fn ready(g: &Game, p: PlayerId, spell: SpellType) -> bool {
    // A world spell whose cast is pending is cast at once (nothing is held for a moment).
    if g.d.spells[spell].ritual_charge.is_some_and(|r| g.player_world_ritual_pending(p, r)) {
        return true;
    }
    ready_for_ritual(g, p, spell)
}

/// Player `p`'s units without its city guards (docs/SIEGES.md: five in every city, they would
/// meet the unit-count conditions below by themselves).
fn units(g: &Game, p: PlayerId) -> i32 {
    g.players[p].num_units() - g.player_num_city_guards(p)
}

/// True once player `p`'s world spell `spell` has its moment by the AI's timing: when the AI
/// starts the world ritual that brings it.
pub fn ready_for_ritual(g: &Game, p: PlayerId, spell: SpellType) -> bool {
    let Some(w) = table(g.d)[spell.idx()] else { return true };
    let pl = &g.players[p];
    let wars = || g.team_get_at_war_count(pl.team, true);
    if let Some(ready) = expert_moment(g, p, w) {
        return ready;
    }
    match w {
        World::Ardor => pl.great_people_created >= 5,
        // (This game's spell, `ffh_core::horde`: enough cities to send a squad each.)
        World::ForTheHorde => crate::horde::worth_calling(g, p),
        World::Legends | World::Rally => pl.num_cities() >= 5,
        World::IntoTheMist => units(g, p) >= 40,
        World::ReligiousFervor => g.player_get_state_religion(p).is_some_and(|r| pl.cities.iter().filter(|&&c| g.cities[c].has_religion[r]).count() >= 5),
        // (Decided by `expert_moment`.)
        World::RagingSeas | World::MarchOfTheTrees | World::Sanctuary | World::DivineRetribution | World::VeilOfNight => false,
        World::Revelry => pl.total_population >= 25,
        World::Warcry => units(g, p) >= 25 && wars() > 0,
        World::Worldbreak => g.get_global_counter() >= 50,
    }
}

/// The moments an expert would pick for the world spells FfH's conditions almost never allowed
/// (the owner's rule that civilizations use their own mechanics; docs/AI.md, "World spells"):
/// `None` keeps FfH's condition.
/// - Raging Seas (a storm the Lanun steer over the sea for 15 turns): at war with a civilization
///   (where it goes: `lanun_khazad.rs`).
/// - Worldbreak (every unit in a foreign city takes the Armageddon counter as damage, and cities
///   burn): at war with a civilization once the counter is 20. FfH waited for 50, never reached.
/// - March of the Trees (the Ljosalfar's forests rise as Treants), Sanctuary (no enemy enters the
///   Elohim's land) and Divine Retribution (the Mercurians'): at war with a civilization. FfH
///   waited for two wars at once: 2 casts in 30 Ljosalfar games and 2 in 22 Elohim games.
/// - Religious Fervor (a priest in each of our cities, with experience by the number that have
///   our state religion): FfH's five cities of the religion, or three that are two thirds of ours (a small
///   Malakim empire never had five).
fn expert_moment(g: &Game, p: PlayerId, w: World) -> Option<bool> {
    let pl = &g.players[p];
    let team = pl.team;
    let barb = g.barbarian_team();
    let civ_war = || g.teams.keys().any(|t| t != team && t != barb && g.teams[t].alive_count > 0 && g.at_war(team, t));
    Some(match w {
        World::RagingSeas | World::MarchOfTheTrees | World::Sanctuary | World::DivineRetribution => civ_war(),
        // Veil of Night (every unit of the Svartalfar ambushes for a few turns): for a war.
        World::VeilOfNight => crate::civs::world_spell::war_or_preparing(g, p),
        // Into the Mist (the Sidar's; `civs/sidar.rs`): for a war, or with 60 units.
        World::IntoTheMist => crate::civs::world_spell::war_or_preparing(g, p) || units(g, p) >= 60,
        World::Worldbreak => g.get_global_counter() >= 20 && civ_war(),
        World::ReligiousFervor => g.player_get_state_religion(p).is_some_and(|r| {
            let with = pl.cities.iter().filter(|&&c| g.cities[c].has_religion[r]).count();
            with >= 5 || (with >= 3 && with * 3 >= pl.cities.len() * 2)
        }),
        _ => return None,
    })
}
