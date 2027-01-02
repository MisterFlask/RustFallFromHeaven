//! What the human sees (design §4.4-4.7): the views and queries, built from the human team's
//! side through a [`Viewer`] (the fog rules are in [`fog`]), or from the true state under debug
//! reveal (replies then carry `"reveal": true`).
//!
//! Every type-valued field of a reply is an integer index (design §4.1); `data` maps them back to
//! names. Moves are in C++ `MOVE_DENOMINATOR` units (60 per move).
//!
//! * [`view`] and [`status`] here; [`map`] (map arrays, `plot`), [`units`] (`group` with its
//!   actions, `path`, `combat`), [`city`] (the city screen), [`player`] (`techs`, `civics`,
//!   `religions`, `players`), [`diplo`] (`trade` and the deal checks of `propose_deal`),
//!   [`crusade`] (`crusades`: calls, lending, loans; docs/CRUSADE.md), [`sea`] and [`seas`] (the
//!   sea: range, named seas, `sea`, `seas`; docs/NAVAL.md),
//!   [`rituals`] (the world rituals: the view's `rituals`, the world-spell button's words, the
//!   production list's ritual line; docs/CARDS.md),
//!   [`speech`] (what a leader says: `speech`, the leader moments),
//!   [`data`] (the static tables, with [`improvement_help`]), [`text`] (`text`, `ascii`,
//!   `inspect`); [`help`] writes the help texts (what a tech, a building, ... does).

pub mod achievements;
pub mod armageddon;
pub mod armies;
pub mod battles;
pub mod cards;
pub mod capitulation;
pub mod casus_belli;
pub mod governors;
pub mod guards;
pub mod city;
pub mod crusade;
pub mod data;
pub mod diplo;
pub mod explore;
pub mod fog;
pub mod help;
pub mod hotkeys;
pub mod improvement_help;
pub mod keywords;
pub mod map;
pub mod marks;
pub mod planar_gate;
pub mod player;
pub mod perks;
pub mod raids;
pub mod raid_war;
pub mod sieges;
pub mod outposts;
pub mod place;
pub mod plan;
pub mod reasons;
pub mod reasons_spell;
pub mod reasons_event;
pub mod reasons_orders;
pub mod refusal;
pub mod rituals;
pub mod sea;
pub mod seas;
pub mod speech;
pub mod speeds;
pub mod squads;
pub mod trade;
pub mod text;
pub mod unit_card;
pub mod units;
pub mod vassals;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::query::Ctx;
use crate::session::{phase, Phase};

/// The human's side of the game: the game, the human and its team, and whether debug reveal is
/// on. The fog predicates are methods ([`fog`]).
#[derive(Copy, Clone)]
pub struct Viewer<'a> {
    pub g: &'a Game,
    pub h: PlayerId,
    pub team: TeamId,
    /// Debug reveal: the true state (marked in replies).
    pub reveal: bool,
}

impl<'a> Viewer<'a> {
    pub fn new(g: &'a Game, h: PlayerId, reveal: bool) -> Viewer<'a> {
        Viewer { g, h, team: g.players[h].team, reveal }
    }

    pub fn d(&self) -> &'static GameData {
        self.g.d
    }
}

/// A city's name as text (ffh-core stores the `TXT_KEY_CITY_*` key of a generated name).
pub fn city_name(g: &Game, c: CityId) -> String {
    crate::names::text(g.d, &g.cities[c].name).to_string()
}

/// Whether city `c` is a stronghold (`KEYWORD_STRONGHOLD`; the rules' `Game::city_is_stronghold`):
/// a barbarian city that holds a True Wonder. A civilization's wonder city is not one.
pub fn is_stronghold(g: &Game, c: CityId) -> bool {
    g.city_is_stronghold(c)
}

/// The city nearest plot (x, y) among `cities` (by plot distance; ties: the first listed) and
/// whether (x, y) is that city's own plot: how a place is named for people, instead of its
/// coordinates ("in Prespur", "near Prespur").
pub fn nearest_city(g: &Game, cities: impl IntoIterator<Item = CityId>, x: i32, y: i32) -> Option<(CityId, bool)> {
    let c = cities.into_iter().filter(|&c| g.cities.contains(c)).min_by_key(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y))?;
    Some((c, g.cities[c].x == x && g.cities[c].y == y))
}

/// Where (x, y) is, by the human's nearest city: `in Prespur` (its plot), `near Prespur`;
/// `None` when the human has no city.
pub fn near_own_city(v: &Viewer, x: i32, y: i32) -> Option<String> {
    let (c, here) = nearest_city(v.g, v.g.players[v.h].cities.iter().copied(), x, y)?;
    Some(format!("{} {}", if here { "in" } else { "near" }, city_name(v.g, c)))
}

/// A player's name as text (some leader names are text keys: `TXT_KEY_LEADER_BARBARIAN`).
pub fn player_name(g: &Game, p: PlayerId) -> String {
    crate::names::resolve_keys(g.d, &g.player_get_name(p)).into_owned()
}

/// The FfH mana bonuses in the order the main interface lists them (CvMainInterface.py
/// `manaTypes1` + `manaTypes2`).
pub const MANA: [&str; 18] = [
    "BONUS_MANA_AIR",
    "BONUS_MANA_BODY",
    "BONUS_MANA_CHAOS",
    "BONUS_MANA_DEATH",
    "BONUS_MANA_EARTH",
    "BONUS_MANA_ENCHANTMENT",
    "BONUS_MANA_ENTROPY",
    "BONUS_MANA_FIRE",
    "BONUS_MANA_ICE",
    "BONUS_MANA_LAW",
    "BONUS_MANA_LIFE",
    "BONUS_MANA_METAMAGIC",
    "BONUS_MANA_MIND",
    "BONUS_MANA_NATURE",
    "BONUS_MANA_SHADOW",
    "BONUS_MANA_SPIRIT",
    "BONUS_MANA_SUN",
    "BONUS_MANA_WATER",
];

/// The phase word of `status` (`decision` while a blocking decision is open).
pub fn phase_name(g: &Game, h: PlayerId, decision: bool, observe: Option<i32>) -> &'static str {
    if decision {
        return "decision";
    }
    let phase = match observe {
        Some(to_play) => crate::session::observed_phase(g, h, to_play),
        None => phase(g, h),
    };
    match phase {
        Phase::Human(_) => "human",
        Phase::Running => "running",
        Phase::Over => "over",
    }
}

/// `status` (design §4.3; the transport adds `version`, `ms_in_phase` and the crash report).
pub fn status(v: &Viewer, ctx: &Ctx) -> Json {
    let g = v.g;
    // Observed (autorun), a victory leaves the game EXTENDED: it is over for the observer.
    let decided = g.game_state == GameStateType::GAMESTATE_OVER || (ctx.observe.is_some() && g.game_state != GameStateType::GAMESTATE_ON);
    let over = decided.then(|| crate::jobj! { "winner_team" => g.winner, "winner_teams" => g.winners.clone(), "victory" => Json::opt_idx(g.victory) });
    crate::jobj! {
        "phase" => phase_name(g, v.h, ctx.decision.is_some(), ctx.observe),
        "turn" => g.game_turn(),
        "year" => g.game_turn_year(),
        "human" => v.h,
        "active_players" => g.player_ids().filter(|&p| g.players[p].turn_active).collect::<Vec<_>>(),
        "view_version" => crate::query::UiState::lock(ctx.ui).view_version as i64,
        "decision" => ctx.decision.map(|d| d.to_json()),
        "over" => over,
        "reveal" => v.reveal,
        // The AI autoplay's turns left (`autoplay`; the client offers to stop it while it runs);
        // observed, the turns left to play.
        "ai_auto_play" => ctx.observe.unwrap_or(g.ai_auto_play),
        // An AI-only game watched by an observer (`human` is the player the view follows).
        "observe" => ctx.observe.is_some(),
        "build" => crate::BUILD_COMMIT,
    }
}

/// The human player's empire summary (the top bar).
pub fn me(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let h = v.h;
    let pl = &g.players[h];
    let research = g.player_get_current_research(h).map(|t| {
        crate::jobj! {
            "tech" => Json::idx(t),
            "progress" => g.teams[v.team].research_progress[t],
            "cost" => g.team_get_research_cost(v.team, t),
            "turns" => g.player_get_research_turns_left(h, t, true),
            "rate" => g.player_calculate_research_rate(h, Some(t)),
        }
    });
    let mana: Vec<Json> = MANA
        .iter()
        .filter_map(|n| d.ty::<BonusType>(n))
        .map(|b| crate::jobj! { "bonus" => Json::idx(b), "count" => g.player_get_num_available_bonuses(h, b) })
        .collect();
    crate::jobj! {
        "player" => h,
        "team" => v.team,
        "alignment" => Json::opt_idx(pl.alignment),
        // The alive civilizations (barbarians and crusade Hosts aside): the score's fair share is 100% / this.
        "civs_alive" => g.count_civ_players_alive(),
        "gold_parts" => gold_parts(g, h),
        "name" => crate::view::player_name(g, h),
        "civ" => Json::opt_idx(g.player_get_civilization_type(h)),
        "leader" => Json::opt_idx(g.player_get_leader_type(h)),
        "gold" => pl.gold,
        "gold_rate" => g.player_calculate_gold_rate(h),
        "research" => research,
        // Changes since the last view drive the discovery dialogs, including mid-turn gifts
        // and Future Tech (repeatable technologies never set has_tech). Exclude cards.
        "tech_counts" => {
            let team = &g.teams[v.team];
            let mut known = Json::obj();
            for t in d.techs.keys() {
                let info = &d.techs[t];
                let count = if info.repeat { team.tech_count[t] } else { i32::from(team.has_tech[t]) };
                if count > 0 && !info.disable && info.card.is_none() {
                    known.set(&t.idx().to_string(), count);
                }
            }
            known
        },
        // Inspiration (docs/PORTING.md, "Inspiration"): the Inspired techs not known yet, and the
        // turn of the next draw.
        "inspired" => Json::Arr(pl.inspired.iter().filter(|&&t| !g.team_is_has_tech(v.team, Some(t))).map(|&t| Json::idx(t)).collect()),
        "inspiration_next" => g.player_inspiration_next_turn(h),
        "research_queue" => Json::Arr(pl.research_queue.iter().map(|&t| Json::idx(t)).collect()),
        "research_rate" => g.player_calculate_research_rate(h, None),
        "commerce_percent" => pl.commerce_percent.to_vec(),
        "flexible" => (0..CommerceType::NUM).map(|c| g.player_is_commerce_flexible(h, CommerceType::from_usize(c))).collect::<Vec<_>>(),
        "anarchy" => pl.anarchy_turns,
        "golden_age" => pl.golden_age_turns,
        "state_religion" => Json::opt_idx(g.player_get_state_religion(h)),
        "civics" => Json::Arr(pl.civics.iter().map(|&c| Json::opt_idx(c)).collect()),
        "score" => g.player_score[h],
        "armageddon" => g.get_global_counter(),
        // The Armageddon deck as the human knows it (docs/CARDS.md): each slot's card when
        // revealed or seen ahead, else hidden.
        "doom" => crate::view::cards::doom_json(v),
        "mana" => Json::Arr(mana),
        "squad_places" => g.player_squad_places(h),
        // The military civic (docs/MUSTER.md, section 5): the map's strip lists whole forces.
        "military_state" => g.player_commission_civic(h).is_some(),
        "stasis" => crate::jobj! {
            "research" => pl.disable_research, "production" => pl.disable_production, "spells" => pl.disable_spellcasting,
        },
        "alive" => pl.alive,
        // The sea (docs/NAVAL.md, 3.1): the team's range, null while the range rule does not
        // apply to it (no city).
        "sea_range" => crate::view::sea::team_range(g, v.team),
        // The empire's own actions (the top bar's buttons): its world spell.
        "world_actions" => crate::view::units::world_actions(v),
        // Military State / soldier upkeep (docs/MUSTER.md): surfaced in the top bar while a pool
        // levy is active or soldiers exceed the allowance.
        "muster_pool" => armies::pool_summary(v),
        "soldier_upkeep" => {
            let t = g.player_soldier_tally(h);
            if t.over > 0 {
                crate::jobj! {
                    "counted" => t.counted,
                    "allowance" => t.allowance,
                    "over" => t.over,
                    "cost" => t.cost,
                    "calc" => g.player_soldier_upkeep_calc(h),
                }
            } else {
                Json::Null
            }
        },
        // Player options by PlayerOptionType index (`set_option` changes a few of them).
        "options" => pl.options.iter().copied().collect::<Vec<bool>>(),
        "ai_auto_play" => g.ai_auto_play,
    }
}

/// Where the gold rate comes from (the financial advisor): the gold of the cities' commerce and of
/// deals, and the costs C++ `calculateInflatedCosts` takes: units (with the free ones), units
/// outside the borders, city maintenance and the inflation on those. `income +
/// deals - units - supply - maintenance - inflation` is `calculateBaseNetGold`,
/// the gold rate while research is flexible (else `research_fixed`: the rules take the shortfall of
/// both).
pub fn gold_parts(g: &Game, h: PlayerId) -> Json {
    let pl = &g.players[h];
    let units = g.player_calculate_unit_cost(h);
    let supply = g.player_calculate_unit_supply(h);
    let maintenance = g.player_get_total_maintenance(h);
    let inflated = g.player_calculate_inflated_costs(h);
    let ub = g.player_calculate_unit_cost_breakdown(h);
    let support_calc = if ub.soldier_support_limit > 0 && !g.player_is_anarchy(h) && pl.disable_production <= 0 {
        let cities = g.player_num_real_cities(h);
        let rate = ub.soldier_support_limit / cities;
        let eligible = g.player_soldier_tally(h).soldiers;
        let paid = ub.paid_units + ub.supported_soldiers;
        Json::from(vec![
            format!("Soldier support · {cities} × {rate} per city = {} places.", ub.soldier_support_limit),
            format!("{eligible} soldiers with upkeep and {paid} ordinary charges before support. {} covered.", ub.supported_soldiers),
            format!("Unit upkeep falls from {} to {units} gold per turn before inflation.", units + ub.soldier_support_saved),
            "Extra upkeep above the soldier allowance is unchanged.".to_string(),
        ])
    } else {
        Json::Null
    };
    // The curve's gold within `units`: its share of the costs before the handicap's percents.
    let before = ub.base_unit_cost + ub.military_cost + ub.extra_cost + ub.soldier_cost;
    let soldiers = if ub.soldier_cost > 0 && before > 0 { (units as i64 * ub.soldier_cost as i64 / before as i64) as i32 } else { 0 };
    let soldiers_calc = if ub.soldier_cost > 0 {
        let mut lines = g.player_soldier_upkeep_calc(h);
        if soldiers != ub.soldier_cost {
            lines.push(format!("After the difficulty's unit cost: {soldiers} gold per turn."));
        }
        Json::from(lines)
    } else {
        Json::Null
    };
    crate::jobj! {
        "income" => g.player_get_commerce_rate(h, CommerceType::COMMERCE_GOLD),
        "deals" => pl.gold_per_turn,
        "units" => units,
        "units_count" => pl.num_units(),
        "units_free" => ub.free_units.min(pl.num_units()),
        "unit_support_calc" => support_calc,
        "military_count" => pl.num_military_units,
        "military_free" => ub.free_military_units,
        "supply" => supply,
        "supply_units" => g.player_calculate_unit_supply_breakdown(h).paid_units,
        "maintenance" => maintenance,
        "inflation" => inflated - (units + supply + maintenance),
        "inflation_rate" => g.player_calculate_inflation_rate(h),
        "research_fixed" => !g.player_is_commerce_flexible(h, CommerceType::COMMERCE_RESEARCH),
        // The soldiers' upkeep curve (docs/MUSTER.md, section 4): its share of `units` (after the
        // handicap's percents, as `units`), and its calculation.
        "soldiers" => soldiers,
        "soldiers_calc" => soldiers_calc,
        // Vassal commerce tribute (docs/VASSALS.md, section 6).
        "vassal_tribute_x100" => g.player_vassal_tribute_total_received_x100(h),
        "vassal_tribute_gold_x100" => g.player_vassal_tribute_in_x100(h, CommerceType::COMMERCE_GOLD),
        "vassal_tribute_research_x100" => g.player_vassal_tribute_in_x100(h, CommerceType::COMMERCE_RESEARCH),
        "vassal_tribute_calc" => {
            let lines = g.player_vassal_tribute_calc(h);
            if lines.is_empty() { Json::Null } else { Json::from(lines) }
        },
    }
}

/// Player `p`'s attitude towards the human with its reasons: `[[reason, n]]` summing to the score
/// the AI turns into an attitude (ffh-ai's `attitude_parts`), and the score of the next better
/// attitude (null at Friendly). A teammate or a master's vassal is Friendly whatever the score.
fn attitude_json(g: &Game, p: PlayerId, h: PlayerId) -> (Json, Json, Json) {
    let (tp, th) = (g.players[p].team, g.players[h].team);
    if tp == th || (g.teams[tp].vassal[th] && !g.teams[tp].capitulated) {
        let why = if tp == th { "same team" } else { "your vassal" };
        return (Json::Arr(vec![crate::jarr![why, 0]]), Json::Null, Json::Null);
    }
    let parts = ffh_ai::diplomacy::attitude_parts(g, p, h);
    let score: i32 = parts.iter().map(|t| t.1).sum();
    let now = ffh_ai::diplomacy::attitude_of_score(score);
    let next = (score + 1..score + 12).find(|&r| ffh_ai::diplomacy::attitude_of_score(r) != now).filter(|_| now != AttitudeType::ATTITUDE_FRIENDLY);
    (Json::Arr(parts.iter().map(|(w, n)| crate::jarr![*w, *n]).collect()), Json::from(score), Json::from(next))
}

/// The players the human knows, from its side (the `view`'s list).
pub fn players_brief(v: &Viewer) -> Json {
    let g = v.g;
    let mut out = Vec::new();
    for p in g.player_ids() {
        if p == v.h || !v.player_met(p) || !g.players[p].ever_alive {
            continue;
        }
        let pl = &g.players[p];
        let t = pl.team;
        let (attitude_parts, attitude_score, attitude_next) = if pl.alive && !g.player_is_barbarian(p) { attitude_json(g, p, v.h) } else { (Json::Null, Json::Null, Json::Null) };
        let master = pl.alive.then(|| g.player_master(p)).flatten();
        out.push(crate::jobj! {
            "id" => p,
            "name" => crate::view::player_name(g, p),
            "alignment" => Json::opt_idx(pl.alignment),
            "state_religion" => Json::opt_idx(g.player_get_state_religion(p)),
            "attitude_parts" => attitude_parts,
            "attitude_score" => attitude_score,
            "attitude_next" => attitude_next,
            "leader" => Json::opt_idx(g.player_get_leader_type(p)),
            "civ" => Json::opt_idx(g.player_get_civilization_type(p)),
            "team" => t,
            "barbarian" => g.player_is_barbarian(p),
            // Which wild faction besides the Barbarians it is: the client's flags and colours.
            "wild" => wild_key(g, p),
            // A crusade's Host, also once its crusade ended (docs/CRUSADE.md): no civilization.
            "host" => g.player_is_host_slot(p),
            "alive" => pl.alive,
            "war" => g.at_war(v.team, t),
            // A raid war (docs/RAIDS.md, section 13): `war` is true in it too.
            "raid_war" => g.team_in_raid_war(v.team, t),
            // Casus belli (docs/RAIDS.md, section 14): the line under the leader's words when it
            // declared a war of conquest on the human, null otherwise.
            "declared_on_us" => crate::view::casus_belli::declared_on_us(g, v.team, t),
            "attitude" => if pl.alive { Json::idx(g.player_ai_get_attitude(p, v.h, true)) } else { Json::Null },
            "open_borders" => g.teams[v.team].open_borders[t],
            "defensive_pact" => g.teams[v.team].defensive_pact[t],
            "vassal_of_us" => g.teams[t].vassal[v.team],
            "our_master" => g.teams[v.team].vassal[t],
            "master" => master,
            "master_name" => master.map(|m| crate::view::player_name(g, m)),
            "score" => g.player_score[p],
            "contact" => g.player_can_contact(v.h, p),
        });
    }
    Json::Arr(out)
}

/// The head order of a city's queue: `{order, type, turns}` (`turns` null for a process).
pub fn production(g: &Game, c: CityId) -> Json {
    let city = &g.cities[c];
    let Some(o) = city.order_queue.first() else { return Json::Null };
    let turns = match o.order_type {
        OrderType::ORDER_MAINTAIN => Json::Null,
        _ => Json::from(g.city_production_turns_left(c)),
    };
    crate::jobj! { "order" => Json::idx(o.order_type), "type" => o.data1, "turns" => turns }
}

/// The cities the human has revealed: own cities in full, foreign ones by name and owner (size
/// and defence while visible).
pub fn cities(v: &Viewer) -> Json {
    let g = v.g;
    let mut out = Vec::new();
    // Walls and the palisade (the buildings of those classes).
    let wall_classes = ["BUILDINGCLASS_WALLS", "BUILDINGCLASS_PALISADE"].map(|n| g.d.ty::<BuildingClassType>(n));
    let walls: Vec<BuildingType> = g.d.buildings.keys().filter(|&b| g.d.buildings[b].building_class_type.is_some_and(|k| wall_classes.contains(&Some(k)))).collect();
    for (c, city) in g.cities.iter() {
        if !v.city_revealed(c) {
            continue;
        }
        let own = city.owner == v.h || v.reveal;
        let visible = v.city_visible(c);
        let mut j = crate::jobj! {
            "id" => c,
            "owner" => city.owner,
            "x" => city.x,
            "y" => city.y,
            "name" => city_name(g, c),
            "capital" => g.city_is_capital(c),
            "wonder" => Json::opt_idx(city.wonder),
            "wonder_band" => city.wonder.map(|w| ffh_core::deck::wonder_band(g.d, w)),
            "stronghold" => is_stronghold(g, c),
            // The Endless Winter's city (docs/ARMAGEDDON_ENDING.md): where it stands, for its mark.
            "winter" => armageddon::city_winter(v, c),
            "visible" => visible,
            "size" => visible.then_some(city.population),
            "specialty" => visible.then(|| city.specialty.map(|s| g.specialty_text(s, city.specialty_class, city.specialty_mana))).flatten(),
            "perk" => if visible { perks::city(g, c).map(|p| p.to_json()).unwrap_or(Json::Null) } else { Json::Null },
            "defense" => visible.then(|| g.city_defense_modifier(c, false)),
            // The city art's curtain wall (docs/ART.md 9.3), seen like its size.
            "walls" => visible.then(|| walls.iter().any(|&b| g.city_num_building(c, b) > 0)),
            // Sieges (docs/SIEGES.md): besieged.
            "besieged" => visible.then(|| g.city_is_besieged(c)),
            "siege" => sieges::city(v, c),
            // City guards (docs/SIEGES.md; view/guards.rs has the fields), while the city is
            // visible: the HD-2D plate's pips, the plot tooltip's count.
            "guards" => if visible { guards::city(v, c, false) } else { Json::Null },
            // Raids (docs/RAIDS.md, section 8): contested, overrun or stripped, for both sides while
            // the city is visible (the banner's label and ring).
            "raid" => raids::city(v, c),
            // An enemy's capital of the war (docs/VASSALS.md, section 7): the hold towards its
            // capitulation, for the map's mark.
            "hold" => capitulation::city(g, v.h, c),
            // The sea (docs/NAVAL.md, section 10): a port of the human's team (its tooltip on
            // the Sea layer names the range it gives).
            "sea_port" => crate::view::sea::is_own_port(v, c),
            // Named seas (docs/NAVAL.md, 4.4 and 10): the harbour, open or blockaded (null on no
            // sea): the banner's mark and the city panel's line.
            "harbour" => crate::view::seas::harbour_json(v, c),
        };
        // This game's outposts (docs/NAVAL.md, 9.2 and 10): the banner's mark, the list's row.
        crate::view::outposts::city_fields(v, c, &mut j);
        // A ritual under way (ffh-core `ffh::rituals`): its name, the map's and the minimap's
        // mark, and its type (which look the 3D map's beam and storm take: r3d/ritual.js). Its
        // plot is visible to every team while it lasts (ffh-core `ffh::rituals`).
        if visible || own {
            if let Some(ritual) = g.city_head_ritual(c) {
                j.set("ritual", crate::view::rituals::ritual_name(g.d, ritual));
                j.set("ritual_type", crate::view::rituals::ritual_type(g.d, ritual));
            }
        }
        if own {
            j.set("production", production(g, c));
            j.set("idle", !g.city_is_production(c) && !city.production_automated && !city.outpost);
            j.set("automated_production", city.production_automated);
            j.set("food_turns", g.city_food_turns_left(c));
            // A non-growing city's food_turns is food remaining, not a turn estimate.
            j.set("food_difference", g.city_food_difference(c, true));
            j.set("disorder", g.city_is_disorder(c));
        }
        out.push(j);
    }
    Json::Arr(out)
}

/// One unit as the human sees it: own units in full, foreign ones by type, owner and health.
pub fn unit_json(v: &Viewer, u: UnitId) -> Json {
    let g = v.g;
    let unit = &g.units[u];
    let mut j = crate::jobj! {
        "id" => u,
        "look" => battles::appearance_json(g.unit_appearance(u), g.unit_is_hero(u)),
        // A civilization's names would give away a disguised owner.
        "name" => (!unit.name.is_empty()).then(|| crate::names::text(g.d, &unit.name)),
        "owner" => g.units[u].owner,
        "type" => Json::idx(unit.unit_type),
        "x" => unit.x,
        "y" => unit.y,
        "hp" => g.unit_curr_hit_points(u),
        "max_hp" => g.unit_max_hit_points(u),
        // The map shows the passengers of every visible boat, including foreign ones.
        "boats" => g.unit_is_in_boats(u),
        // In a besieged city of its own: no heal from the city (docs/SIEGES.md).
        "besieged" => g.unit_plot_opt(u).and_then(|p| g.map.plots[p].plot_city).is_some_and(|c| g.cities.contains(c) && g.city_team(c) == g.unit_get_team(u) && g.city_is_besieged(c)),
        "siege" => g.unit_plot_opt(u).and_then(|p| g.map.plots[p].plot_city).map(|c| sieges::city(v, c)).unwrap_or(Json::Null),
        "level" => unit.level,
        // Its force (docs/UNIT_STATS.md, "Ratings"; x10, shown /10): the map's stack tags sum it.
        "force" => g.unit_force(u),
    };
    // A city guard (docs/SIEGES.md): it stands in its city's guard squad and takes no orders.
    if g.unit_is_city_guard(u) {
        j.set("guard", true);
    }
    if unit.owner == v.h || v.reveal {
        let grp = unit.group;
        j.set("group", grp);
        j.set("moves", g.unit_moves_left(u));
        j.set("max_moves", g.unit_max_moves(u));
        j.set("xp", unit.experience);
        j.set("xp_needed", g.unit_experience_needed(u));
        // A medal promises an order the player can give this unit now. Automatic
        // soldiers, guards and units with no legal offer do not get one.
        j.set("promo_ready", units::can_choose_promotion(g, u));
        j.set("activity", grp.filter(|&gr| g.groups.contains(gr)).map(|gr| Json::idx(g.groups[gr].activity_type)));
        j.set("transport", unit.transport_unit);
        j.set("summon_turns", (unit.duration > 0).then_some(unit.duration));
        // Its bound summon (docs/ENGAGEMENTS.md, "Summons"): `{spell, type, n, lost, chosen}`
        // (`chosen`: bound by the player, not its strongest by default), or null.
        if let Some(sp) = g.unit_bound_summon(u) {
            j.set("summon", crate::jobj! {
                "spell" => Json::idx(sp),
                "type" => Json::opt_idx(g.d.spells[sp].create_unit_type),
                "n" => g.unit_command_count(u),
                "lost" => unit.summon_lost,
                "chosen" => unit.bound_summon == Some(sp),
            });
        }
        // This game's armies (docs/ARMIES.md): its army, or the city whose garrison it is in.
        j.set("army", unit.army);
        j.set("garrison", g.unit_garrison_city(u));
        j.set("army_unit", g.unit_is_army_unit(u));
        // Waypoints: where it is on its way to (its name; null: none).
        j.set("waypoint", unit.waypoint.map(|wp| g.waypoint_name(wp)));
        // Squads (docs/ENGAGEMENTS.md, "Squads"): its squad, its number on the plot, its cell and
        // whether the squad is Auto (null: in no squad).
        j.set("squad", squads::unit_squad(g, u));
        if g.unit_in_squads(u) && !g.unit_is_city_guard(u) {
            j.set(if g.unit_is_hero(u) { "hero" } else { "can_escort" }, true);
        }
        // A warship's wear (the Sea layer's pip).
        j.set("wear", g.unit_sea_wear_percent(u));
        // The Break ice order under way: its line (`Breaking ice: 2 turns.`).
        if unit.breaking_ice.is_some() {
            let n = g.unit_get_immobile_timer(u);
            j.set("breaking_ice", format!("Breaking ice: {}.", if n == 1 { "1 turn".to_string() } else { format!("{n} turns") }));
        }
        // What it does at a failing seal's site (`Restoring the seal (Blight): 2 turns.`).
        if let Some((i, a)) = g.unit_doom_acting(u) {
            let left = if a.left == 1 { "1 turn".to_string() } else { format!("{} turns", a.left) };
            j.set("doom_act", format!("{} the seal ({}): {left}.", if a.defile { "Breaking" } else { "Restoring" }, g.doom_slot_name(i)));
        }
    }
    // Engagement combat: its role, A, Dv and max HP (`hp` / `max_hp` stay the duel's percent).
    battles::unit_fields(g, u, &mut j);
    // Its attack on a land plot is a battle, not the duel (the rules' `unit_attack_engages`).
    if g.unit_attack_engages(u) {
        j.set("engages", true);
    }
    // A hero's Wounds (ffh_core::unit::fallen): the line and its calculation, when it has some.
    if let Some((text, calc)) = g.unit_wounds_calc(u) {
        j.set("wounds", crate::jobj! { "n" => unit.wounds, "text" => text, "calc" => Json::Arr(calc.into_iter().map(Json::from).collect()) });
    }
    // Reinforced (Ritual: Upgrade, the Luchuirp's golems): its line, when it has stacks.
    if unit.reinforced > 0 {
        j.set("reinforced", reinforced_line(unit.reinforced));
    }
    // Trade (docs/TRADE.md, section 9): a caravan in a route, its route and plunder (visible
    // caravans only).
    let caravan = trade::unit_caravan(v, u);
    if !caravan.is_null() {
        j.set("caravan", caravan);
    }
    // The type whose figure it is drawn with, when not its own (a caravan on water: a ship).
    if let Some(t) = trade::unit_art(g, u) {
        j.set("art", Json::idx(t));
    }
    // A crusade Host's unit (docs/CRUSADE.md): who lent it (the lender's banner is public, as the
    // Host's own owner is).
    if let Some(rec) = unit.lent.as_ref() {
        j.set("lent_by", rec.lender);
    }
    j
}

/// A unit's stacks of Reinforced, for people: `Reinforced x2: +20% hit points.`
pub fn reinforced_line(n: i32) -> String {
    format!("Reinforced x{n}: +{}% hit points.", 10 * n)
}

/// The units the human sees: its own (creation order), then visible foreign ones (id order). A
/// unit that stands in a squad also carries `stand` (`{rank, cell, large}`: where the map draws
/// it, [`squads::stands`]).
pub fn units(v: &Viewer) -> Json {
    units_json(v, &seen_units(v))
}

/// The ids [`units`] lists.
fn seen_units(v: &Viewer) -> Vec<UnitId> {
    let g = v.g;
    let mut ids: Vec<UnitId> = g.players[v.h].units.clone();
    for (u, unit) in g.units.iter() {
        if unit.owner != v.h && v.unit_visible(u) {
            ids.push(u);
        }
    }
    ids
}

/// The client's name of a wild faction other than the Barbarians (`flags.js` CIV_FLAGS).
fn wild_key(g: &Game, p: PlayerId) -> Option<&'static str> {
    [(g.animal_player(), "animals"), (g.devil_player(), "devils"), (g.guardian_player(), "guardians")].into_iter().find(|&(w, _)| w == p).map(|(_, key)| key)
}

/// The owners of the units the human sees, as the map names them beside their stacks
/// (r3d/hud.js): `[{id, leader, civ}]` in player order, `leader` null for the barbarians, who have none.
fn unit_owners(v: &Viewer, ids: &[UnitId]) -> Json {
    let g = v.g;
    let owners: std::collections::BTreeSet<PlayerId> = ids.iter().map(|&u| g.units[u].owner).collect();
    Json::Arr(
        owners
            .into_iter()
            .map(|p| {
                let leader = (!g.player_is_barbarian(p)).then(|| crate::view::player_name(g, p));
                crate::jobj! { "id" => p, "leader" => leader, "civ" => g.player_get_civilization_short_description(p) }
            })
            .collect(),
    )
}

fn units_json(v: &Viewer, ids: &[UnitId]) -> Json {
    let stands = squads::stands(v, ids);
    Json::Arr(
        ids.iter()
            .map(|&u| {
                let mut j = unit_json(v, u);
                if let Some(s) = stands.units.get(&u) {
                    j.set("stand", s.json());
                }
                // Its bound summons as its squad shows them (docs/ENGAGEMENTS.md, "Summons"):
                // the map draws them with it.
                if let Some(list) = stands.summons.get(&u) {
                    j.set("summon_figures", Json::Arr(list.iter().map(|(t, s)| crate::jobj! { "type" => Json::idx(*t), "stand" => s.json() }).collect()));
                }
                j
            })
            .collect(),
    )
}

/// The human's groups.
pub fn groups(v: &Viewer) -> Json {
    let g = v.g;
    let out = g.players[v.h].groups.iter().filter(|&&grp| g.groups.contains(grp)).map(|&grp| {
        let group = &g.groups[grp];
        crate::jobj! {
            "id" => grp,
            "head" => g.group_get_head_unit(grp),
            "units" => group.units.clone(),
            "ready" => crate::decision::is_ready_group(g, grp),
            // What Civ4's group cycle selects (W, Enter, the next group after a command, the
            // waiting groups on a plot, the nearest group): C++ `readyToSelect()` with its
            // default `bAny = false`, i.e. every unit can move (`canAllMove`), not only one.
            "selectable" => crate::decision::is_selectable_group(g, grp),
            "busy" => g.group_is_busy(grp),
            "activity" => Json::idx(group.activity_type),
            "missions" => Json::Arr(group.mission_queue.iter().map(|m| crate::jobj! {
                "m" => Json::idx(m.mission_type), "d1" => m.data1, "d2" => m.data2,
            }).collect()),
            "automated" => Json::opt_idx(group.automate_type),
            // docs/EMPIRE.md, section 6: why the player cannot take it off its automation (a
            // worker under a governed civic), else null.
            "automation_locked" => crate::command::worker_order_refusal(g, &group.units).map_or(Json::Null, Json::from),
            "ai_control" => g.group_is_ai_control(grp),
        }
    });
    Json::Arr(out.collect())
}

/// What the texts' `[SPEED=kind:n]` (a number at Normal speed) is in this game, in percent, by kind
/// (`atSpeed` in markup.js): the game speed's column that the rule reads.
fn speed_percents(g: &Game) -> Json {
    let s = &g.d.game_speeds[g.game_speed_type()];
    // (The Adaptive trait and The Deepening count by speeds of their own: `ffh/events.rs`.)
    let adaptive = match s.base.type_.as_str() {
        "GAMESPEED_QUICK" => 75,
        "GAMESPEED_EPIC" => 150,
        "GAMESPEED_MARATHON" => 300,
        _ => 100,
    };
    let cooling = ((49 + g.game_speed_type().i() * 20) * 100 + 88) / 89;
    crate::jobj! {
        "hurry" => s.hurry_percent, "anger" => s.hurry_conscript_anger_percent, "growth" => s.growth_percent,
        "construct" => s.construct_percent, "train" => s.train_percent, "discover" => s.unit_discover_percent,
        "great_work" => s.unit_great_work_percent, "great_people" => s.great_people_percent,
        "golden_age" => s.golden_age_percent, "band" => s.barb_percent, "chance" => s.feature_production_percent,
        "adaptive" => adaptive, "cooling" => cooling,
    }
}

/// `view` (design §4.4).
pub fn view(v: &Viewer, ctx: &Ctx) -> Json {
    let g = v.g;
    let view_version = crate::query::UiState::lock(ctx.ui).view_version as i64;
    let seen = seen_units(v);
    crate::jobj! {
        "view_version" => view_version,
        "turn" => g.game_turn(),
        // What the texts' `[TURNS=n]` (turns at Normal speed) are in this game, in percent.
        "turn_percent" => g.d.game_speeds[g.game_speed_type()].victory_delay_percent,
        "speed" => speed_percents(g),
        "year" => g.game_turn_year(),
        "reveal" => v.reveal,
        "me" => me(v),
        "players" => players_brief(v),
        "vassals_count" => g.player_vassals(v.h).len() as i32,
        "cities" => cities(v),
        "units" => units_json(v, &seen),
        // Who owns the units listed, by name (the map's labels beside the far-zoom pins).
        "owners" => unit_owners(v, &seen),
        "groups" => groups(v),
        // This game's armies: the human's armies.
        "armies" => armies::armies(v),
        // Named seas (docs/NAVAL.md, 10): the seas the human has revealed a plot of, with their
        // state as it can work it out.
        "seas" => seas::seas_json(v),
        // Outposts' lanes (docs/NAVAL.md, 9.3 and 10): the Sea layer's lines (lanes.js).
        "outpost_lanes" => outposts::lanes(v),
        // Trade (docs/TRADE.md, section 9): the human's routes, the others' into its cities, its
        // limits, the Trade layer's lines (trade.js).
        "trade" => trade::trade_json(v),
        // Area effects (the Lanun's storm, the Weather Engine's, the Pillar of Dawn) and the
        // Khazad's tunnels, as the human sees them (marks.js).
        "area_effects" => marks::area_effects(v),
        "delves" => marks::delves(v),
        // Engagement combat (docs/ENGAGEMENTS.md): the human's battles of this turn and the last.
        "battles" => battles::recent(v),
        // World rituals (docs/CARDS.md, "World rituals"): every civilization's ritual as the human
        // may know it (the HUD's rituals element and its full list).
        "rituals" => rituals::rituals(v),
        // Achievements (docs/HUMAN.md): this game's progress, in the order of `data.achievements`;
        // null when the game cannot earn any.
        "achievements" => achievements::progress(v, ctx),
        // C++ `CvPlayer::m_groupCycle`: the order W cycles the waiting groups in
        // (`cycleSelectionGroups`), and whether some group has orders to continue
        // (`hasAutoUnit`: the cycle's wrap then sends AutoMoves).
        "group_cycle" => g.players[v.h].group_cycle.iter().filter(|&&grp| g.groups.contains(grp)).copied().collect::<Vec<_>>(),
        "has_auto_unit" => g.player_has_auto_unit(v.h),
        // Observed, nothing waits: the AI answers its own players.
        "pending" => if ctx.observe.is_some() { crate::decision::Pending::default() } else { crate::decision::pending(g, v.h, ctx.events) }.to_json(),
        "log_next" => ctx.messages.map(|m| m.total()),
        // The leader moments (a leader opening the diplomacy screen): the next index (`moments`).
        "moments_next" => ctx.messages.map(|m| m.moments_total()),
    }
}
