//! Achievements (docs/HUMAN.md, "Achievements"): the list, and how far this game has come with
//! each. A pure read of the game's state.
//! The browser keeps what was earned, across games (`assets/app/achievements.js`): an achievement
//! once seen reached stays earned, so a fact here may stop holding later (gold is spent, a battle's
//! report is dropped).
//!
//! What leaves no trace in the state otherwise (a hero lost) the rules remember as a trophy
//! (`Game::player_earn_trophy`).
//!
//! `data.achievements` is the list: `[{id, group, name, text, flavor, goal}]`: `text` is the bare
//! condition, `flavor` a joke shown under it (may be empty). The view's `achievements` is this
//! game's progress in the list's order: `[have]`. It is null when the game cannot earn any:
//! observed, or played with a testing aid ([`crate::query::UiState::assisted`]).

use ffh_core::deck::doom::DoomState;
use ffh_core::engagement::report::BattleReport;
use ffh_core::engagement::Side;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::utils::is_world_wonder_class;
use ffh_data::*;

use crate::json::Json;
use crate::query::Ctx;
use crate::view::Viewer;

/// What an achievement measures.
#[derive(Copy, Clone)]
enum Fact {
    /// A number of this game's, against the goal.
    Count(fn(&Game, PlayerId) -> i32),
    /// Reached or not (goal 1).
    Is(fn(&Game, PlayerId) -> bool),
    /// A battle of the player's (its report, its side): reached when one fits (goal 1). Reports
    /// of this turn and the last are always kept, so each is seen at the control point after it.
    Battle(fn(&Game, PlayerId, &BattleReport, Side) -> bool),
    /// Won by this victory (goal 1).
    Victory(&'static str),
    /// Won at this difficulty or a harder one (goal 1).
    Handicap(&'static str),
}

struct Achievement {
    id: &'static str,
    group: &'static str,
    name: &'static str,
    text: &'static str,
    /// A joke under the condition; empty: none.
    flavor: &'static str,
    goal: i32,
    fact: Fact,
}

const fn a(id: &'static str, group: &'static str, name: &'static str, text: &'static str, flavor: &'static str, goal: i32, fact: Fact) -> Achievement {
    Achievement { id, group, name, text, flavor, goal, fact }
}

use Fact::*;

const EMPIRE: &str = "Empire";
const WAR: &str = "War";
const MAGIC: &str = "Magic and faith";
const DOOM: &str = "Armageddon";
const VICTORY: &str = "Victory";

/// The achievements, in the order shown. An `id` is what the browser remembers: never reuse or
/// rename one.
#[rustfmt::skip]
const LIST: &[Achievement] = &[
    a("first_city", EMPIRE, "And We Will Call It, \"This Land\"", "Found your first city.", "", 1, Is(|g, h| g.players[h].founded_first_city)),
    a("cities_5", EMPIRE, "Proper Civilization", "Own 5 cities, not counting outposts.", "Don't let it go to your head.", 5, Count(|g, h| g.player_num_real_cities(h))),
    a("cities_12", EMPIRE, "Too Many to Name Properly", "Own 12 cities, not counting outposts.", "", 12, Count(|g, h| g.player_num_real_cities(h))),
    a("city_size_15", EMPIRE, "Vampire Snack", "Grow a city to size 15.", "", 15, Count(|g, h| own_cities(g, h).map(|c| g.cities[c].population).max().unwrap_or(0))),
    a("routes_3", EMPIRE, "Most of the Caravans", "Run 3 trade routes whose caravans have arrived.", "We don't talk about the other caravans.", 3, Count(|g, h| g.routes.iter().filter(|(_, r)| r.owner == h && r.arrived).count() as i32)),
    a("wonder", EMPIRE, "Mind the Scaffolding", "Own a world wonder.", "Dedicated to the workers, several of whom are load-bearing.", 1, Count(wonders)),
    a("vassal", EMPIRE, "Under New Management", "Have a Tributary.", "They keep the old flag for, you know, special occasions.", 1, Is(|g, h| g.player_vassals(h).into_iter().any(|v| !g.player_is_dominion(v)))),
    a("new_city_lost", EMPIRE, "We Hardly Knew Ye", "Lose a city within 10 turns of founding it.", "", 1, Is(|g, _| g.is_has_trophy("TROPHY_FEAT_NEW_CITY_LOST"))),

    a("capture_city", WAR, "Lightly Used City", "Take a city in battle.", "", 1, Battle(|_, _, r, s| took_city(r, s))),
    a("last_city", WAR, "Somebody Should Write This Down", "Take a civilization's last city in battle.", "", 1, Battle(took_last_city)),
    a("stronghold", WAR, "Free Real Estate", "Own a former [KW=KEYWORD_STRONGHOLD]Stronghold[\\KW].", "Nice city. We'll take it!", 1, Is(|g, h| own_cities(g, h).any(|c| g.cities[c].wonder.is_some()))),
    a("barbarians_25", WAR, "It's More Afraid of You", "Kill 25 units of the Barbarians, Animals, Devils, or Seal Guardians.", "", 25, Count(|g, h| g.players[h].wins_vs_barbs)),
    a("hero_lost", WAR, "Gone to a Farm Upstate", "Lose a hero.", "", 1, Is(|g, _| g.is_has_trophy("TROPHY_FEAT_HERO_LOST"))),

    a("holy_city", MAGIC, "Become The Pope", "Own a religion's holy city.", "", 1, Is(|g, h| g.d.religions.keys().any(|r| g.get_holy_city(r).is_some_and(|c| g.cities[c].owner == h)))),
    a("baboon", MAGIC, "Still Bananas", "Turn one of your units into a baboon.", "", 1, Is(|g, _| g.is_has_trophy("TROPHY_FEAT_BABOON"))),

    a("seal_cleansed", DOOM, "That Should Hold", "Restore a [KW=KEYWORD_ARMAGEDDON_CARD]seal[\\KW].", "Said with one hand still on it.", 1, Count(|g, h| seals(g, h, DoomState::Cleansed))),
    a("seal_defiled", DOOM, "It Was Like That When We Found It", "Break a [KW=KEYWORD_ARMAGEDDON_CARD]seal[\\KW].", "", 1, Count(|g, h| g.player_seals_broken(h))),
    a("armageddon", DOOM, "Erebus Goes To Hell", "Be alive when Armageddon begins.", "Hey! That's the name of the game!", 1, Is(|g, h| g.armageddon_began() && g.players[h].alive)),
    a("lifeboat", DOOM, "I Got Mine", "Own a [KW=KEYWORD_LIFEBOAT]lifeboat[\\KW] during Armageddon.", "", 1, Is(|g, h| own_cities(g, h).any(|c| g.city_is_lifeboat(c)))),

    a("win", VICTORY, "Somebody Had to", "Win a game.", "", 1, Is(won)),
    a("win_conquest", VICTORY, "Peace and Quiet", "Win a Conquest victory.", "", 1, Victory("VICTORY_CONQUEST")),
    a("win_domination", VICTORY, "Master of Erebus", "Win a Domination victory.", "", 1, Victory("VICTORY_DOMINATION")),
    a("win_time", VICTORY, "Died of Old Age, Undefeated", "Win at the turn limit.", "The rarest cause of death in Erebus.", 1, Victory("VICTORY_TIME")),
    a("win_mortal", VICTORY, "Well, That Could Have Gone Worse", "Win a Mortal victory.", "", 1, Victory("VICTORY_MORTAL")),
    a("win_demonic", VICTORY, "You'll Get Used to the Heat", "Win a Demonic victory.", "", 1, Victory("VICTORY_DEMONIC")),
    a("win_winter", VICTORY, "Slightly Better Than Literal Hell", "Win an Endless Winter victory.", "", 1, Victory("VICTORY_WINTER")),
    a("win_averted", VICTORY, "Not Today", "Win as Elohim by averting Armageddon.", "", 1, Is(averted_as_elohim)),
    a("win_prince", VICTORY, "Royal Blood", "Win on Prince or harder.", "", 1, Handicap("HANDICAP_PRINCE")),
    a("win_emperor", VICTORY, "Imperial", "Win on Emperor or harder.", "", 1, Handicap("HANDICAP_EMPEROR")),
    a("win_deity", VICTORY, "No One Left to Pray To", "Win on Deity.", "", 1, Handicap("HANDICAP_DEITY")),
];

fn own_cities(g: &Game, h: PlayerId) -> impl Iterator<Item = CityId> + '_ {
    g.players[h].cities.iter().copied().filter(|&c| g.cities.contains(c))
}

fn wonders(g: &Game, h: PlayerId) -> i32 {
    g.d.building_classes.keys().filter(|&c| is_world_wonder_class(g.d, c)).map(|c| g.players[h].building_class_count[c]).sum()
}

/// The seals this player ended this way.
fn seals(g: &Game, h: PlayerId, state: DoomState) -> i32 {
    g.doom.slots.iter().filter(|s| s.state == state && s.by == Some(h)).count() as i32
}

fn took_city(r: &BattleReport, s: Side) -> bool {
    s == Side::Attacker && r.outcome.city_captured.is_some()
}

fn took_last_city(g: &Game, _: PlayerId, r: &BattleReport, s: Side) -> bool {
    let owner = r.place.city.as_ref().map(|c| c.owner);
    took_city(r, s) && owner.is_some_and(|p| g.is_civ_player_slot(p) && !g.player_is_host_slot(p) && !g.players[p].alive)
}

fn won(g: &Game, h: PlayerId) -> bool {
    let team = g.players[h].team;
    g.winner == Some(team) || g.winners.contains(&team)
}

fn averted_as_elohim(g: &Game, h: PlayerId) -> bool {
    won(g, h)
        && g.victory.is_some_and(|v| g.d.type_name(v) == "VICTORY_AVERTED")
        && g.player_get_civilization_type(h).is_some_and(|c| g.d.type_name(c) == "CIVILIZATION_ELOHIM")
}

/// How far `h` has come with `x` in this game (at most the goal).
fn have(g: &Game, h: PlayerId, x: &Achievement) -> Json {
    let is = |b: bool| Json::from(i32::from(b));
    match x.fact {
        Count(f) => Json::from(f(g, h).clamp(0, x.goal)),
        Is(f) => is(f(g, h)),
        Battle(f) => is(g.battle_reports.iter().any(|r| r.side_of(h).is_some_and(|s| f(g, h, r, s)))),
        Victory(v) => is(won(g, h) && g.victory.is_some_and(|w| g.d.type_name(w) == v)),
        Handicap(n) => is(won(g, h) && g.player_get_handicap_type(h) >= g.d.ty::<HandicapType>(n)),
    }
}

/// `data.achievements`: the list.
pub fn data_json() -> Json {
    Json::Arr(
        LIST.iter()
            .map(|x| {
                crate::jobj! {
                    "id" => x.id,
                    "group" => x.group,
                    "name" => x.name,
                    "text" => x.text,
                    "flavor" => x.flavor,
                    "goal" => x.goal,
                }
            })
            .collect(),
    )
}

/// The view's `achievements` (module comment).
pub fn progress(v: &Viewer, ctx: &Ctx) -> Json {
    if ctx.observe.is_some() || crate::query::UiState::lock(ctx.ui).assisted {
        return Json::Null;
    }
    Json::Arr(LIST.iter().map(|x| have(v.g, v.h, x)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ids are the browser's keys: unique. Every type a fact names exists in the data.
    #[test]
    fn the_list_is_sound() {
        let d = ffh_data::global();
        let mut ids: Vec<&str> = LIST.iter().map(|x| x.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), LIST.len());
        for x in LIST {
            assert!(x.goal >= 1 && x.text.ends_with('.'), "{}", x.id);
            match x.fact {
                Victory(v) => assert!(d.ty::<VictoryType>(v).is_some(), "{v}"),
                Handicap(n) => assert!(d.ty::<HandicapType>(n).is_some(), "{n}"),
                Is(_) | Battle(_) => assert_eq!(x.goal, 1, "{}", x.id),
                Count(_) => {}
            }
        }
        assert!(d.ty::<VictoryType>("VICTORY_AVERTED").is_some() && d.ty::<CivilizationType>("CIVILIZATION_ELOHIM").is_some());
    }
}
