//! Achievements (docs/HUMAN.md, "Achievements"): the list, and how far this game has come with
//! each. A pure read of the game's state: no rule knows of them and nothing is saved in `Game`.
//! The browser keeps what was earned, across games (`assets/app/achievements.js`): an achievement
//! once seen reached stays earned, so a fact here may stop holding later (gold is spent, a battle's
//! report is dropped).
//!
//! `data.achievements` is the list: `[{id, group, name, text, goal, across}]`. The view's
//! `achievements` is this game's progress in the list's order: `[have]` as a number, or, where
//! the goal is counted `across` games, the key this game adds (a string) or null. It is null
//! when the game cannot earn any: observed, or played with a testing aid
//! ([`crate::query::UiState::assisted`]).

use ffh_core::deck::doom::DoomState;
use ffh_core::engagement::report::BattleReport;
use ffh_core::engagement::Side;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::utils::is_world_wonder_class;
use ffh_data::*;

use crate::json::Json;
use crate::query::Ctx;
use crate::view::{Viewer, MANA};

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
    /// Counted across games: a won game adds this key; the goal is the number of different keys.
    Across(fn(&Game, PlayerId) -> Option<String>),
}

struct Achievement {
    id: &'static str,
    group: &'static str,
    name: &'static str,
    text: &'static str,
    goal: i32,
    fact: Fact,
}

const fn a(id: &'static str, group: &'static str, name: &'static str, text: &'static str, goal: i32, fact: Fact) -> Achievement {
    Achievement { id, group, name, text, goal, fact }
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
    a("first_city", EMPIRE, "Out of the Ice", "Found your first city.", 1, Is(|g, h| g.players[h].founded_first_city)),
    a("cities_5", EMPIRE, "A Realm Reborn", "Own 5 cities, not counting outposts.", 5, Count(|g, h| g.player_num_real_cities(h))),
    a("cities_12", EMPIRE, "The Sun Never Sets", "Own 12 cities, not counting outposts.", 12, Count(|g, h| g.player_num_real_cities(h))),
    a("city_size_15", EMPIRE, "Metropolis", "Grow a city to size 15.", 15, Count(|g, h| own_cities(g, h).map(|c| g.cities[c].population).max().unwrap_or(0))),
    a("legendary_city", EMPIRE, "The City of a Thousand Songs", "Raise a city to Legendary culture.", 1, Is(legendary_city)),
    a("gold_1000", EMPIRE, "Dragon's Hoard", "Hold 1,000 gold.", 1000, Count(|g, h| g.players[h].gold)),
    a("routes_3", EMPIRE, "Merchant Prince", "Run 3 trade routes whose caravans have arrived.", 3, Count(|g, h| g.routes.iter().filter(|(_, r)| r.owner == h && r.arrived).count() as i32)),
    a("techs_20", EMPIRE, "Lost Lore", "Know 20 technologies.", 20, Count(techs)),
    a("techs_50", EMPIRE, "The Age of Magic Returns", "Know 50 technologies.", 50, Count(techs)),
    a("great_people_3", EMPIRE, "Names for the Ages", "Produce 3 Great People.", 3, Count(|g, h| g.players[h].great_people_created)),
    a("golden_age", EMPIRE, "Golden Age", "Start a Golden Age.", 1, Is(|g, h| g.players[h].golden_age_turns > 0)),
    a("wonder", EMPIRE, "Built to Last", "Own a world wonder.", 1, Count(wonders)),
    a("wonders_5", EMPIRE, "Wonders of Erebus", "Own 5 world wonders.", 5, Count(wonders)),
    a("vassal", EMPIRE, "Bend the Knee", "Have a vassal.", 1, Count(|g, h| g.player_vassals(h).len() as i32)),

    a("battle", WAR, "First Blood", "Win a battle.", 1, Battle(|_, _, r, s| won_battle(r, s))),
    a("flawless", WAR, "Not a Scratch", "Win a battle that kills 4 or more enemy units and none of yours.", 1, Battle(|_, _, r, s| won_battle(r, s) && r.sides[s.index()].fallen == 0 && r.sides[s.other().index()].fallen >= 4)),
    a("outnumbered", WAR, "Against the Odds", "Win a battle against at least twice as many units.", 1, Battle(|_, _, r, s| won_battle(r, s) && r.sides[s.index()].committed > 0 && r.sides[s.other().index()].committed >= 2 * r.sides[s.index()].committed)),
    a("last_standing", WAR, "Last One Standing", "Win a battle with 1 unit left standing and 3 or more lost.", 1, Battle(|_, _, r, s| won_battle(r, s) && r.sides[s.index()].standing == 1 && r.sides[s.index()].fallen >= 3)),
    a("capture_city", WAR, "Conqueror", "Take a city in battle.", 1, Battle(|_, _, r, s| took_city(r, s))),
    a("last_city", WAR, "The End of a People", "Take a civilization's last city in battle.", 1, Battle(took_last_city)),
    a("stronghold", WAR, "Storm the Stronghold", "Own a former [KW=KEYWORD_STRONGHOLD]Stronghold[\\KW].", 1, Is(|g, h| own_cities(g, h).any(|c| g.cities[c].wonder.is_some()))),
    a("barbarians_25", WAR, "Tame the Wilds", "Kill 25 units of the Barbarians, Animals, Devils, or Seal Guardians.", 25, Count(|g, h| g.players[h].wins_vs_barbs)),
    a("hero", WAR, "A Hero Rises", "Have a hero.", 1, Is(|g, h| g.players[h].units.iter().any(|&u| g.unit_is_hero(u)))),
    a("level_6", WAR, "Veteran", "Raise a unit to level 6.", 6, Count(|g, h| g.players[h].highest_unit_level)),
    a("level_10", WAR, "Living Legend", "Raise a unit to level 10.", 10, Count(|g, h| g.players[h].highest_unit_level)),

    a("mana_6", MAGIC, "Attuned", "Have 6 types of mana.", 6, Count(mana_types)),
    a("mana_12", MAGIC, "Weaver of Spheres", "Have 12 types of mana.", 12, Count(mana_types)),
    a("archmage", MAGIC, "Archmage", "Have an Archmage.", 1, Count(|g, h| g.d.ty::<UnitClassType>("UNITCLASS_ARCHMAGE").map_or(0, |c| g.players[h].unit_class_count[c]))),
    a("holy_city", MAGIC, "Seat of the Faith", "Own a religion's holy city.", 1, Is(|g, h| g.d.religions.keys().any(|r| g.get_holy_city(r).is_some_and(|c| g.cities[c].owner == h)))),
    a("world_ritual", MAGIC, "The Stars Are Right", "Complete your world ritual.", 1, Count(|g, h| g.players[h].world_ritual_completions)),
    a("world_spell", MAGIC, "Heard Around the World", "Cast your world spell.", 1, Count(|g, h| g.players[h].world_spell_casts)),

    a("seal_cleansed", DOOM, "Hold the Line", "Restore a [KW=KEYWORD_ARMAGEDDON_CARD]seal[\\KW].", 1, Count(|g, h| seals(g, h, DoomState::Cleansed))),
    a("seal_defiled", DOOM, "Let It Burn", "Break a [KW=KEYWORD_ARMAGEDDON_CARD]seal[\\KW].", 1, Count(|g, h| seals(g, h, DoomState::Failed))),
    a("armageddon", DOOM, "Erebus Goes to Hell", "Be alive when Armageddon begins.", 1, Is(|g, h| g.armageddon_began() && g.players[h].alive)),
    a("lifeboat", DOOM, "Room for One More", "Own a [KW=KEYWORD_LIFEBOAT]lifeboat[\\KW] during Armageddon.", 1, Is(|g, h| own_cities(g, h).any(|c| g.city_is_lifeboat(c)))),

    a("win", VICTORY, "Victorious", "Win a game.", 1, Is(won)),
    a("win_conquest", VICTORY, "None Left Standing", "Win a Conquest victory.", 1, Victory("VICTORY_CONQUEST")),
    a("win_domination", VICTORY, "Master of Erebus", "Win a Domination victory.", 1, Victory("VICTORY_DOMINATION")),
    a("win_time", VICTORY, "Outlast", "Win at the turn limit.", 1, Victory("VICTORY_TIME")),
    a("win_mortal", VICTORY, "Life After the End", "Win a Mortal victory.", 1, Victory("VICTORY_MORTAL")),
    a("win_demonic", VICTORY, "Hell on Erebus", "Win a Demonic victory.", 1, Victory("VICTORY_DEMONIC")),
    a("win_winter", VICTORY, "The Long Night", "Win an Endless Winter victory.", 1, Victory("VICTORY_WINTER")),
    a("win_averted", VICTORY, "Not Today", "Win by averting Armageddon.", 1, Victory("VICTORY_AVERTED")),
    a("win_prince", VICTORY, "Royal Blood", "Win on Prince or harder.", 1, Handicap("HANDICAP_PRINCE")),
    a("win_emperor", VICTORY, "Imperial", "Win on Emperor or harder.", 1, Handicap("HANDICAP_EMPEROR")),
    a("win_deity", VICTORY, "Godslayer", "Win on Deity.", 1, Handicap("HANDICAP_DEITY")),
    a("win_alignments", VICTORY, "Shades of Gray", "Win as a good, a neutral, and an evil civilization.", 3, Across(|g, h| g.players[h].alignment.map(|x| g.d.type_name(x).to_string()))),
    a("win_civs", VICTORY, "Many Banners", "Win as 5 different civilizations.", 5, Across(|g, h| g.player_get_civilization_type(h).map(|x| g.d.type_name(x).to_string()))),
];

fn own_cities(g: &Game, h: PlayerId) -> impl Iterator<Item = CityId> + '_ {
    g.players[h].cities.iter().copied().filter(|&c| g.cities.contains(c))
}

fn legendary_city(g: &Game, h: PlayerId) -> bool {
    let top = g.d.ty::<CultureLevelType>("CULTURELEVEL_LEGENDARY");
    top.is_some() && own_cities(g, h).any(|c| g.cities[c].culture_level >= top)
}

/// The technologies the team knows (cards and retired ones left out).
fn techs(g: &Game, h: PlayerId) -> i32 {
    let has = &g.teams[g.players[h].team].has_tech;
    g.d.techs.iter_enumerated().filter(|(t, i)| has[*t] && !i.disable && i.card.is_none()).count() as i32
}

fn wonders(g: &Game, h: PlayerId) -> i32 {
    g.d.building_classes.keys().filter(|&c| is_world_wonder_class(g.d, c)).map(|c| g.players[h].building_class_count[c]).sum()
}

fn mana_types(g: &Game, h: PlayerId) -> i32 {
    MANA.iter().filter_map(|n| g.d.ty::<BonusType>(n)).filter(|&b| g.player_get_num_available_bonuses(h, b) > 0).count() as i32
}

/// The seals this player ended this way.
fn seals(g: &Game, h: PlayerId, state: DoomState) -> i32 {
    g.doom.slots.iter().filter(|s| s.state == state && s.by == Some(h)).count() as i32
}

fn won_battle(r: &BattleReport, s: Side) -> bool {
    r.outcome.loser == Some(s.other())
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

/// How far `h` has come with `x` in this game (at most the goal).
fn have(g: &Game, h: PlayerId, x: &Achievement) -> Json {
    let is = |b: bool| Json::from(i32::from(b));
    match x.fact {
        Count(f) => Json::from(f(g, h).clamp(0, x.goal)),
        Is(f) => is(f(g, h)),
        Battle(f) => is(g.battle_reports.iter().any(|r| r.side_of(h).is_some_and(|s| f(g, h, r, s)))),
        Victory(v) => is(won(g, h) && g.victory.is_some_and(|w| g.d.type_name(w) == v)),
        Handicap(n) => is(won(g, h) && g.player_get_handicap_type(h) >= g.d.ty::<HandicapType>(n)),
        Across(f) => Json::from(if won(g, h) { f(g, h) } else { None }),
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
                    "goal" => x.goal,
                    "across" => matches!(x.fact, Across(_)),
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
                Count(_) | Across(_) => {}
            }
        }
        assert!(d.ty::<UnitClassType>("UNITCLASS_ARCHMAGE").is_some() && d.ty::<CultureLevelType>("CULTURELEVEL_LEGENDARY").is_some());
        assert!(d.techs.iter().filter(|i| !i.disable && i.card.is_none()).count() >= 60, "techs_50 is within reach");
    }
}
