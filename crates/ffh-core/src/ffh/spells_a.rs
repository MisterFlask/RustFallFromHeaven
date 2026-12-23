//! Port of CvSpellInterface.py, part a: Python lines 1-1843 -- the module's own
//! `findClearPlot`, the `postCombat*` unit callbacks and the spell callbacks from
//! `reqAddToFleshGolem` through `spellPillarofFire` (part b, `spells_b.rs`, continues with
//! `reqPirateCove`). The dispatchers at the top of the Python module (`cast`, `canCast`,
//! `effect`, `atRange`, `onMove`, `onMoveFeature`, `vote`, `miscast`, `postCombatLost`,
//! `postCombatWon`) are `spells.rs` + `dispatch.rs`. Each Python function is a private Rust
//! `fn` (its doc comment names the Python function) registered by its Python name in the
//! `find_*` lookups below.
//!
//! Porting notes:
//! - UI-only Python is omitted (`CyInterface().addMessage`, `CyEngine().triggerEffect`).
//! - `isHuman()` branches are ported as written (most of them restrict when an AI may cast).
//! - `for i in range(pPlot.getNumUnits()): pUnit = pPlot.getUnit(i)` reads the plot's *live*
//!   unit list by index, with the count fixed when the loop starts. Where the loop body can
//!   change that list (damage that kills a transport -- its cargo dies at once -- or makes an
//!   immortal unit rebirth, war declarations that bump units, units created on the plot) the
//!   port does the same (`plot_unit`); past the end of the list Python gets the NULL
//!   `CyUnit`, whose methods return defaults, and each such loop reproduces what that does.
//! - `PyPlayer(p).getUnitList()` is a snapshot of the player's units that are not dead
//!   (PyHelpers skips `isDead()` units); a unit deleted while such a loop runs is skipped
//!   (Python would call a dangling `CyUnit`).
//! - `CyMap().plot(x, y)` off the map is the NULL `CyPlot` (`None` here): `getNumUnits()` is
//!   -1, `getFeatureType()`/`getImprovementType()`/`getOwner()` are -1, `isOwned()`/`isCity()`
//!   are false.
//! - `CvInitCore::reassignPlayerAdvanced` (Impersonate Leader) has no ffh-core method yet; it
//!   is ported here as `reassign_player_advanced`.

use crate::ffh::dispatch::*;
use crate::ffh::game_utils::py_div;
use crate::ffh::pycall::PyCall;
use crate::game::Game;
use crate::ids::*;
use crate::utils::is_world_unit_class;
use ffh_data::*;

// ---------------------------------------------------------------------------------------------
// Lookups
// ---------------------------------------------------------------------------------------------

/// PyResult functions (`spellX`).
pub fn find_spell(name: &str) -> Option<SpellFn> {
    let f: SpellFn = match name {
        "spellAddToFleshGolem" => spell_add_to_flesh_golem,
        "spellAddToWolfPack" => spell_add_to_wolf_pack,
        "spellArdor" => spell_ardor,
        "spellArenaBattle" => spell_arena_battle,
        "spellCallBlizzard" => spell_call_blizzard,
        "spellCallForm" => spell_call_form,
        "spellCallOfTheGrave" => spell_call_of_the_grave,
        "spellCommanderJoin" => spell_commander_join,
        "spellCommanderJoinDecius" => spell_commander_join_decius,
        "spellCommanderSplit" => spell_commander_split,
        "spellConvertCityBasium" => spell_convert_city_basium,
        "spellConvertCityRantine" => spell_convert_city_rantine,
        "spellCreateBatteringRam" => spell_create_battering_ram,
        "spellCreateDenBear" => spell_create_den_bear,
        "spellCreateDenLion" => spell_create_den_lion,
        "spellCrush" => spell_crush,
        "spellDestroyUndead" => spell_destroy_undead,
        "spellDisrupt" => spell_disrupt,
        "spellDivineRetribution" => spell_divine_retribution,
        "spellDomination" => spell_domination,
        "spellEarthquake" => spell_earthquake,
        "spellEnterPortal" => spell_enter_portal,
        "spellEntertain" => spell_entertain,
        "spellExploreLair" => spell_explore_lair,
        "spellExploreLairEpic" => spell_explore_lair_epic,
        "spellFeast" => spell_feast,
        "spellFeed" => spell_feed,
        "spellForTheHorde" => spell_for_the_horde,
        "spellFormWolfPack" => spell_form_wolf_pack,
        "spellGiftVampirism" => spell_gift_vampirism,
        "spellGiveHammerToCraftsman" => spell_give_hammer_to_craftsman,
        "spellHastursRazor" => spell_hasturs_razor,
        "spellHeal" => spell_heal,
        "spellHealingSalve" => spell_healing_salve,
        "spellHeraldsCall" => spell_heralds_call,
        "spellHireArcher" => spell_hire_archer,
        "spellHireChariot" => spell_hire_chariot,
        "spellHireGoblin" => spell_hire_goblin,
        "spellHireUnits" => spell_hire_units,
        "spellHireWolfRider" => spell_hire_wolf_rider,
        "spellHyboremsWhisper" => spell_hyborems_whisper,
        "spellImpersonateLeader" => spell_impersonate_leader,
        "spellInquisition" => spell_inquisition,
        "spellIntoTheMist" => spell_into_the_mist,
        "spellIraUnleashed" => spell_ira_unleashed,
        "spellKidnap" => spell_kidnap,
        "spellLegends" => spell_legends,
        "spellMezmerizeAnimal" => spell_mezmerize_animal,
        "spellMirror" => spell_mirror,
        "spellPeace" => spell_peace,
        "spellPeaceSevenPines" => spell_peace_seven_pines,
        "spellPillarofFire" => spell_pillar_of_fire,
        _ => return None,
    };
    Some(f)
}

/// PyRequirement functions (`reqX`).
pub fn find_req(name: &str) -> Option<ReqFn> {
    let f: ReqFn = match name {
        "reqAddToFleshGolem" => req_add_to_flesh_golem,
        "reqAddToFreakShowHuman" => req_add_to_freak_show_human,
        "reqAddToWolfPack" => req_add_to_wolf_pack,
        "reqArdor" => req_ardor,
        "reqArenaBattle" => req_arena_battle,
        "reqCallBlizzard" => req_call_blizzard,
        "reqCallForm" => req_call_form,
        "reqCallOfTheGrave" => req_call_of_the_grave,
        "reqCommanderJoin" => req_commander_join,
        "reqConvertCityBasium" => req_convert_city_basium,
        "reqConvertCityRantine" => req_convert_city_rantine,
        "reqCreateDenBear" => req_create_den_bear,
        "reqCreateDenLion" => req_create_den_lion,
        "reqCrewBuccaneers" => req_crew_buccaneers,
        "reqCrewLongshoremen" => req_crew_longshoremen,
        "reqCrewNormalCrew" => req_crew_normal_crew,
        "reqCrewSkeletonCrew" => req_crew_skeleton_crew,
        "reqCrush" => req_crush,
        "reqDeclareNationality" => req_declare_nationality,
        "reqDestroyUndead" => req_destroy_undead,
        "reqDispelMagic" => req_dispel_magic,
        "reqDisrupt" => req_disrupt,
        "reqDivineRetribution" => req_divine_retribution,
        "reqDomination" => req_domination,
        "reqEarthquake" => req_earthquake,
        "reqEscape" => req_escape,
        "reqExploreLair" => req_explore_lair,
        "reqFeast" => req_feast,
        "reqFeed" => req_feed,
        "reqForTheHorde" => req_for_the_horde,
        "reqFormWolfPack" => req_form_wolf_pack,
        "reqGiftVampirism" => req_gift_vampirism,
        "reqHastursRazor" => req_hasturs_razor,
        "reqHeal" => req_heal,
        "reqHealingSalve" => req_healing_salve,
        "reqHellfire" => req_hellfire,
        "reqHeraldsCall" => req_heralds_call,
        "reqHide" => req_hide,
        "reqHireScorpionClan" => req_hire_scorpion_clan,
        "reqHyboremsWhisper" => req_hyborems_whisper,
        "reqImpersonateLeader" => req_impersonate_leader,
        "reqInquisition" => req_inquisition,
        "reqIntoTheMist" => req_into_the_mist,
        "reqIraUnleashed" => req_ira_unleashed,
        "reqKidnap" => req_kidnap,
        "reqLegends" => req_legends,
        "reqLichdom" => req_lichdom,
        "reqMask" => req_mask,
        "reqMezmerizeAnimal" => req_mezmerize_animal,
        "reqMirror" => req_mirror,
        "reqPeace" => req_peace,
        "reqPeaceSevenPines" => req_peace_seven_pines,
        "reqPillarofFire" => req_pillar_of_fire,
        _ => return None,
    };
    Some(f)
}

/// Unit-only effects: promotion PyPerTurn (`effectX`), spell PyMiscast (`miscastX`).
/// None are left in this part of the module.
pub fn find_unit_fn(name: &str) -> Option<UnitFn> {
    match name {
        _ => None,
    }
}

/// Plot callbacks: improvement/feature PythonOnMove (`onMoveX`), improvement PythonAtRange
/// (`atRangeX`). None are defined in this part of the module.
pub fn find_plot_fn(name: &str) -> Option<PlotFn> {
    match name {
        _ => None,
    }
}

/// Post-combat callbacks (`postCombatX`).
pub fn find_combat_fn(name: &str) -> Option<CombatFn> {
    let f: CombatFn = match name {
        "postCombatConsumePaladin" => post_combat_consume_paladin,
        "postCombatDonal" => post_combat_donal,
        "postCombatExplode" => post_combat_explode,
        "postCombatHeal50" => post_combat_heal50,
        "postCombatIra" => post_combat_ira,
        "postCombatMimic" => post_combat_mimic,
        "postCombatAcheron" => post_combat_acheron,
        "postCombatArs" => post_combat_ars,
        "postCombatAuricAscendedLost" => post_combat_auric_ascended_lost,
        "postCombatAuricAscendedWon" => post_combat_auric_ascended_won,
        "postCombatBasium" => post_combat_basium,
        "postCombatBrigitHeld" => post_combat_brigit_held,
        "postCombatBuboes" => post_combat_buboes,
        "postCombatHyborem" => post_combat_hyborem,
        "postCombatLeviathan" => post_combat_leviathan,
        "postCombatOrthus" => post_combat_orthus,
        "postCombatStephanos" => post_combat_stephanos,
        "postCombatTreant" => post_combat_treant,
        "postCombatYersinia" => post_combat_yersinia,
        "postCombatReduceCombat1" => post_combat_reduce_combat1,
        "postCombatReducePopulation" => post_combat_reduce_population,
        "postCombatLostSailorsDirge" => post_combat_lost_sailors_dirge,
        "postCombatSplit" => post_combat_split,
        "postCombatWolfRider" => post_combat_wolf_rider,
        _ => return None,
    };
    Some(f)
}

/// Vote PyResult functions (`voteX`). None are defined in this part of the module.
pub fn find_vote_fn(name: &str) -> Option<VoteFn> {
    match name {
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Helpers (Python idioms)
// ---------------------------------------------------------------------------------------------

/// `pUnit.getX()`, `pUnit.getY()`.
fn xy(g: &Game, u: UnitId) -> (i32, i32) {
    (g.units[u].x, g.units[u].y)
}

/// `for iiX in range(x - r, x + r + 1): for iiY in range(y - r, y + r + 1): pPlot =
/// CyMap().plot(iiX, iiY)`: `(iiX, iiY, plot)` in that order (x outer, y inner); `None` is
/// the NULL plot (off the map).
fn square(g: &Game, x: i32, y: i32, r: i32) -> Vec<(i32, i32, Option<PlotIdx>)> {
    let mut v = Vec::with_capacity(((2 * r + 1) * (2 * r + 1)) as usize);
    for xx in x - r..x + r + 1 {
        for yy in y - r..y + r + 1 {
            v.push((xx, yy, g.map.plot_xy(xx, yy)));
        }
    }
    v
}

/// `pPlot.getUnit(i)`: the unit at index `i` of the plot's current unit list, or `None` (the
/// NULL `CyUnit`) past its end.
fn plot_unit(g: &Game, p: PlotIdx, i: usize) -> Option<UnitId> {
    g.map.plots[p].units.get(i).copied()
}

/// `pPlot.getNumUnits()` (of a real plot).
fn num_units(g: &Game, p: PlotIdx) -> usize {
    g.map.plots[p].units.len()
}

/// `caster.plot().getPlotCity()`. Every spell below that uses it is `bInCityOnly` in XML (C++
/// `canCast` tests that before the Python runs), so `None` (the NULL `CyCity`) cannot happen
/// there; requirements still answer what Python would.
fn caster_city(g: &Game, caster: UnitId) -> Option<CityId> {
    g.map.plots[g.unit_plot(caster)].plot_city
}

/// `PyPlayer(p).getUnitList()` (PyHelpers): snapshot of the player's units, skipping dead ones.
fn py_unit_list(g: &Game, p: PlayerId) -> Vec<UnitId> {
    g.players[p].units.iter().copied().filter(|&u| !g.unit_is_dead(u)).collect()
}

/// `PyPlayer(p).getCityList()` + `pyCity.GetCy()`: the player's cities, in list order.
fn py_city_list(g: &Game, p: PlayerId) -> Vec<CityId> {
    g.players[p].cities.clone()
}

/// `gc.getPlayer(p).getUnit(iID)`: the unit if `p` owns it (C++ unit ids are per player);
/// `None` is the NULL `CyUnit`.
fn player_get_unit(g: &Game, p: PlayerId, id: Option<UnitId>) -> Option<UnitId> {
    let id = id?;
    match g.units.get(id) {
        Some(unit) if unit.owner == p => Some(id),
        _ => None,
    }
}

/// `pPlayer.initUnit(eUnit, iX, iY, UnitAITypes.NO_UNITAI, DirectionTypes.DIRECTION_SOUTH)`.
fn init_unit(g: &mut Game, p: PlayerId, unit: UnitType, x: i32, y: i32) -> UnitId {
    g.player_init_unit(p, unit, x, y, None, Some(DirectionType::DIRECTION_SOUTH))
}

/// `if pPlayer.isHuman(): t = ...; if not CyGame().isHasTrophy(t): CyGame().changeTrophyValue(t, 1)`.
fn trophy_if_human(g: &mut Game, p: PlayerId, t: &str) {
    if g.players[p].human && !g.is_has_trophy(t) {
        g.change_trophy_value(t, 1);
    }
}

/// `for iTrait in range(gc.getNumTraitInfos()): [if iTrait != keep:] if pPlayer.hasTrait(iTrait):
/// pPlayer.setHasTrait(iTrait, False)`.
fn remove_traits(g: &mut Game, p: PlayerId, keep: Option<TraitType>) {
    for t in g.d.traits.keys() {
        if Some(t) != keep && g.players[p].traits[t] {
            g.player_set_has_trait(p, t, false);
        }
    }
}

/// `eTeam.isAtWar(iTeam)` for the caster's team (`gc.getTeam(pPlayer.getTeam())`).
fn caster_at_war(g: &Game, caster: UnitId, team: TeamId) -> bool {
    let my_team = g.players[g.units[caster].owner].team;
    g.teams[my_team].at_war[team]
}

/// `CyGame().reassignPlayerAdvanced(eOldID, eNewID, iTimer)` = C++
/// `CvInitCore::reassignPlayerAdvanced` (CvInitCore.cpp:426-497), which has no ffh-core method
/// yet. Both must be civ slots. The two slots swap who plays them: the setup's handicap, slot
/// status and human flag (C++ also swaps e-mail, SMTP host, slot claim, playable/minor flags,
/// net id, ready flag and checksums, which have no equivalent here) and the controllers (the
/// port's form of the slot claim / net id). Player options move from the old to the new slot
/// (the old slot's are cleared); `setActivePlayer` is UI. Both players then update their team
/// and human flag, and with a timer the new slot becomes a temporary player of `old`.
fn reassign_player_advanced(g: &mut Game, old: PlayerId, new: PlayerId, timer: i32) {
    crate::player::turn::reassign_player_advanced(g, old, new, timer);
}

// ---------------------------------------------------------------------------------------------
// Module helper
// ---------------------------------------------------------------------------------------------

/// Whether [`find_clear_plot`] without a unit takes `pl` for a plot that is water or not as `water`.
fn is_clear_plot(g: &Game, pl: PlotIdx, water: bool) -> bool {
    num_units(g, pl) == 0 && g.plot_is_water(pl) == water && !g.plot_is_impassable(pl) && g.map.plots[pl].plot_city.is_none()
}

/// `findClearPlot(pUnit, plot)` (CvSpellInterface.py's own copy; CustomFunctions has another
/// with a different RNG label). `unit = None` is Python's `pUnit == -1`. The best-scoring plot
/// (later plots win ties), or `None` (Python -1).
fn find_clear_plot(g: &mut Game, unit: Option<UnitId>, plot: PlotIdx) -> Option<PlotIdx> {
    let mut best_plot = None;
    let mut best_value = 0;
    let Some(u) = unit else {
        let (x, y) = (g.map.plots[plot].x, g.map.plots[plot].y);
        let water = g.plot_is_water(plot);
        for (_, _, pl) in square(g, x, y, 1) {
            // NULL plot: getNumUnits() is -1, so it never scores.
            let Some(pl) = pl else { continue };
            let mut current = 0;
            if is_clear_plot(g, pl, water) {
                current += 5;
            }
            if current >= 1 {
                current += g.soren_rand_num(5, "findClearPlot");
                if current >= best_value {
                    best_plot = Some(pl);
                    best_value = current;
                }
            }
        }
        return best_plot;
    };
    let (x, y) = xy(g, u);
    let owner = g.units[u].owner;
    for (xx, yy, pl) in square(g, x, y, 1) {
        // NULL plot: getNumUnits() is -1 and there is no city, so it never scores.
        let Some(pl) = pl else { continue };
        let mut current = 0;
        if num_units(g, pl) == 0 && g.unit_can_move_or_attack_into(u, pl, false) {
            current += 5;
        }
        for i in 0..num_units(g, pl) {
            let other = g.map.plots[pl].units[i];
            if g.units[other].owner == owner && g.unit_can_move_or_attack_into(u, pl, false) {
                current += 15;
            }
        }
        if let Some(c) = g.map.plots[pl].plot_city {
            if g.cities[c].owner == owner {
                current += 50;
            }
        }
        if x == xx && y == yy {
            current = 0;
        }
        if current >= 1 {
            current += g.soren_rand_num(5, "findClearPlot");
            if current >= best_value {
                best_plot = Some(pl);
                best_value = current;
            }
        }
    }
    best_plot
}

// ---------------------------------------------------------------------------------------------
// postCombat* (pCaster = the unit whose type names the callback, pOpponent = the other one)
// ---------------------------------------------------------------------------------------------

/// `u` is a passing copy (the Hall of Mirrors, the Black Mirror) or a temporary unit, not the hero
/// or monster itself: its fall is no feat and costs its owner nothing.
fn is_copy(g: &Game, u: UnitId) -> bool {
    g.units[u].duration > 0 || g.units[u].has_promotion[g.d.t::<PromotionType>("PROMOTION_ILLUSION")]
}

/// `postCombatConsumePaladin(pCaster, pOpponent)`.
fn post_combat_consume_paladin(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if g.unit_get_unit_class_type(opponent) == g.d.t::<UnitClassType>("UNITCLASS_PALADIN") {
        let owner = g.units[caster].owner;
        g.unit_set_damage(caster, 0, Some(owner));
    }
}

/// `postCombatDonal(pCaster, pOpponent)`.
fn post_combat_donal(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    let d = g.d;
    let opp = &g.units[opponent];
    if opp.has_promotion[d.t::<PromotionType>("PROMOTION_DEMON")] || opp.has_promotion[d.t::<PromotionType>("PROMOTION_UNDEAD")] {
        g.unit_set_has_promotion(caster, d.t::<PromotionType>("PROMOTION_RECRUITER"), true);
    }
}

/// `postCombatExplode(pCaster, pOpponent)`.
fn post_combat_explode(g: &mut Game, caster: UnitId, _opponent: UnitId, _call: &PyCall) {
    let d = g.d;
    let forest = d.t::<FeatureType>("FEATURE_FOREST");
    let jungle = d.t::<FeatureType>("FEATURE_JUNGLE");
    let forest_new = d.t::<FeatureType>("FEATURE_FOREST_NEW");
    let smoke = d.t::<ImprovementType>("IMPROVEMENT_SMOKE");
    let fire = d.t::<DamageType>("DAMAGE_FIRE");
    let (x, y) = xy(g, caster);
    for (xx, yy, pl) in square(g, x, y, 1) {
        if xx == x && yy == y {
            continue;
        }
        let Some(pl) = pl else { continue };
        let feature = g.map.plots[pl].feature_type;
        if (feature == Some(forest) || feature == Some(jungle) || feature == Some(forest_new))
            && g.soren_rand_num(100, "Flames Spread") <= d.defines.flames_spread_chance
        {
            let mut valid = true;
            if let Some(imp) = g.map.plots[pl].improvement_type {
                if d.improvements[imp].permanent {
                    valid = false;
                }
            }
            if valid {
                g.plot_set_improvement_type(pl, Some(smoke));
            }
        }
        g.plot_do_damage(pl, 10, 100, Some(caster), Some(fire), false);
    }
}

/// `postCombatHeal50(pCaster, pOpponent)`.
fn post_combat_heal50(g: &mut Game, caster: UnitId, _opponent: UnitId, _call: &PyCall) {
    let damage = g.units[caster].damage;
    if damage > 0 {
        let owner = g.units[caster].owner;
        g.unit_set_damage(caster, py_div(damage, 2), Some(owner));
    }
}

/// `postCombatIra(pCaster, pOpponent)`.
fn post_combat_ira(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    // FfH: -3 strength while under 32; here on the sheet's scale (docs/PORTING.md).
    if g.unit_is_alive(opponent) && g.unit_attack_rating(caster) < 320 {
        g.unit_change_attack_points(caster, -30);
        g.unit_change_defense_points(caster, -30);
    }
}

/// `postCombatMimic(pCaster, pOpponent)`.
fn post_combat_mimic(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    let d = g.d;
    let excluded = [
        d.t::<PromotionType>("PROMOTION_CHANNELING3"),
        d.t::<PromotionType>("PROMOTION_DIVINE"),
        d.t::<PromotionType>("PROMOTION_BRONZE_WEAPONS"),
        d.t::<PromotionType>("PROMOTION_IRON_WEAPONS"),
        d.t::<PromotionType>("PROMOTION_MITHRIL_WEAPONS"),
        d.t::<PromotionType>("PROMOTION_GREAT_COMMANDER"),
        // (The mark of a unit a Font of Rebirth has saved.)
        d.t::<PromotionType>("PROMOTION_REBORN"),
    ];
    let mut list_proms = Vec::new();
    let mut count = 0;
    for prom in d.promotions.keys() {
        if g.units[caster].has_promotion[prom] {
            count += 1;
        } else if g.units[opponent].has_promotion[prom]
            && !d.promotions[prom].equipment
            && d.promotions[prom].training.is_none()
            && !excluded.contains(&prom)
            && !d.promotions[prom].race
        {
            list_proms.push(prom);
        }
    }
    if !list_proms.is_empty() {
        count += 1;
        let rnd = g.soren_rand_num(list_proms.len() as i32, "Mimic");
        g.unit_set_has_promotion(caster, list_proms[rnd as usize], true);
    }
    if count >= 20 {
        let owner = g.units[caster].owner;
        trophy_if_human(g, owner, "TROPHY_FEAT_MIMIC_20");
    }
}

/// `postCombatAcheron(pCaster, pOpponent)`.
fn post_combat_acheron(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_ACHERON");
}

/// `postCombatArs(pCaster, pOpponent)`.
fn post_combat_ars(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_ARS");
}

/// `postCombatAuricAscendedLost(pCaster, pOpponent)`.
fn post_combat_auric_ascended_lost(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[caster].owner;
    remove_traits(g, p, None);
    if g.units[opponent].has_promotion[g.d.t::<PromotionType>("PROMOTION_GODSLAYER")] {
        let opp_owner = g.units[opponent].owner;
        trophy_if_human(g, opp_owner, "TROPHY_FEAT_GODSLAYER");
    }
}

/// `postCombatAuricAscendedWon(pCaster, pOpponent)`.
fn post_combat_auric_ascended_won(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    if g.units[opponent].has_promotion[g.d.t::<PromotionType>("PROMOTION_GODSLAYER")] {
        let p = g.units[caster].owner;
        remove_traits(g, p, None);
        let opp_owner = g.units[opponent].owner;
        g.unit_kill(caster, true, Some(opp_owner));
        trophy_if_human(g, opp_owner, "TROPHY_FEAT_GODSLAYER");
    }
}

/// `postCombatBasium(pCaster, pOpponent)`.
fn post_combat_basium(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    if !g.unit_is_immortal(caster) {
        let p = g.units[caster].owner;
        remove_traits(g, p, None);
        let opp_owner = g.units[opponent].owner;
        trophy_if_human(g, opp_owner, "TROPHY_DEFEATED_BASIUM");
    }
}

/// `postCombatBrigitHeld(pCaster, pOpponent)`.
fn post_combat_brigit_held(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let pl = g.unit_plot(caster);
    if g.map.plots[pl].improvement_type == Some(g.d.t::<ImprovementType>("IMPROVEMENT_RING_OF_CARCER")) {
        g.plot_set_improvement_type(pl, None);
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_FEAT_RESCUE_BRIGIT");
}

/// `postCombatBuboes(pCaster, pOpponent)`.
fn post_combat_buboes(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_BUBOES");
}

/// `postCombatHyborem(pCaster, pOpponent)`.
fn post_combat_hyborem(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    if !g.unit_is_immortal(caster) {
        let p = g.units[caster].owner;
        let fallow = g.d.t::<TraitType>("TRAIT_FALLOW");
        remove_traits(g, p, Some(fallow));
        let opp_owner = g.units[opponent].owner;
        trophy_if_human(g, opp_owner, "TROPHY_DEFEATED_HYBOREM");
    }
}

/// `postCombatLeviathan(pCaster, pOpponent)`.
fn post_combat_leviathan(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_LEVIATHAN");
}

/// `postCombatOrthus(pCaster, pOpponent)`.
fn post_combat_orthus(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_ORTHUS");
}

/// `postCombatStephanos(pCaster, pOpponent)`.
fn post_combat_stephanos(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_STEPHANOS");
}

/// `postCombatTreant(pCaster, pOpponent)`.
fn post_combat_treant(g: &mut Game, caster: UnitId, _opponent: UnitId, _call: &PyCall) {
    let pl = g.unit_plot(caster);
    let forest_new = g.d.t::<FeatureType>("FEATURE_FOREST_NEW");
    if g.map.plots[pl].feature_type.is_none() && g.plot_can_have_feature(pl, Some(forest_new)) {
        g.plot_set_feature_type(pl, Some(forest_new));
    }
}

/// `postCombatYersinia(pCaster, pOpponent)`.
fn post_combat_yersinia(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    trophy_if_human(g, p, "TROPHY_DEFEATED_YERSINIA");
}

/// `postCombatReduceCombat1(pCaster, pOpponent)`.
fn post_combat_reduce_combat1(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    // FfH: -5 strength while above 5; here on the sheet's scale (docs/PORTING.md).
    if g.unit_is_alive(opponent) && g.unit_attack_rating(caster) > 50 {
        g.unit_change_attack_points(caster, -50);
        g.unit_change_defense_points(caster, -50);
    }
}

/// `postCombatReducePopulation(pCaster, pOpponent)`.
fn post_combat_reduce_population(g: &mut Game, _caster: UnitId, opponent: UnitId, _call: &PyCall) {
    let pl = g.unit_plot(opponent);
    if let Some(c) = g.map.plots[pl].plot_city {
        if g.cities[c].population > 1 {
            g.city_change_population(c, -1);
        }
    }
}

/// `postCombatLostSailorsDirge(pCaster, pOpponent)`.
fn post_combat_lost_sailors_dirge(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if is_copy(g, caster) {
        return;
    }
    let p = g.units[opponent].owner;
    let trigger = g.d.t::<EventTriggerType>("EVENTTRIGGER_SAILORS_DIRGE_DEFEATED");
    let (x, y) = xy(g, caster);
    g.player_init_triggered_data(p, trigger, true, None, x, y, Some(p), None, None, None, None, None);
}

/// `postCombatSplit(pCaster, pOpponent)`.
fn post_combat_split(g: &mut Game, caster: UnitId, _opponent: UnitId, _call: &PyCall) {
    // A battle's summon is the battle's only (docs/ENGAGEMENTS.md, "Summons"): it leaves no units
    // on the map.
    if g.units[caster].battle_summon {
        return;
    }
    let d = g.d;
    let weak = d.t::<PromotionType>("PROMOTION_WEAK");
    let strong = d.t::<PromotionType>("PROMOTION_STRONG");
    if !g.units[caster].has_promotion[weak] {
        let p = g.units[caster].owner;
        let unit_type = g.units[caster].unit_type;
        let (x, y) = xy(g, caster);
        let new1 = init_unit(g, p, unit_type, x, y);
        let new2 = init_unit(g, p, unit_type, x, y);
        g.unit_set_has_promotion(new1, strong, false);
        g.unit_set_has_promotion(new2, strong, false);
        g.unit_set_damage(new1, 25, None);
        g.unit_set_damage(new2, 25, None);
        if !g.units[caster].has_promotion[strong] {
            g.unit_set_has_promotion(new1, weak, true);
            g.unit_set_has_promotion(new2, weak, true);
        }
        g.units[new1].duration = g.units[caster].duration;
        g.units[new2].duration = g.units[caster].duration;
    }
}

/// `postCombatWolfRider(pCaster, pOpponent)`: a duel's. An engagement makes the rider itself,
/// once, after the Goblin's last kill (`engagement/apply.rs`, step 3).
fn post_combat_wolf_rider(g: &mut Game, caster: UnitId, opponent: UnitId, _call: &PyCall) {
    if wolf_rider_due(g, caster, opponent) {
        make_wolf_rider(g, caster);
    }
}

/// Does its victory over `loser` make `u` a Wolf Rider: a Goblin (`postCombatWolfRider`) that beat
/// a Wolf or a Wolf Pack? Not one that became a rider already and is only waiting to be removed.
pub(crate) fn wolf_rider_due(g: &Game, u: UnitId, loser: UnitId) -> bool {
    let d = g.d;
    let beaten = g.units[loser].unit_type;
    d.units[g.units[u].unit_type].py_post_combat_won.starts_with("postCombatWolfRider")
        && !g.units[u].death_delay
        && (beaten == d.t::<UnitType>("UNIT_WOLF") || beaten == d.t::<UnitType>("UNIT_WOLF_PACK"))
}

/// The Wolf Rider that takes `u`'s place, in its group. No order of the player's: the group keeps its
/// waypoints.
pub(crate) fn make_wolf_rider(g: &mut Game, u: UnitId) -> UnitId {
    let p = g.units[u].owner;
    let (x, y) = xy(g, u);
    let rider_type = g.d.t::<UnitType>("UNIT_WOLF_RIDER");
    // (With the Goblin's unit AI: `unit_convert` gives it that, and a change would take the Rider out
    // of the group.)
    let unit_ai = g.units[u].ai_type;
    let rider = g.player_init_unit(p, rider_type, x, y, unit_ai, Some(DirectionType::DIRECTION_SOUTH));
    if let Some(group) = g.units[u].group {
        // (Joining a group ends its units' waypoints: they are put back.)
        let ways: Vec<_> = g.groups[group].units.clone().into_iter().map(|o| (o, g.units[o].waypoint.take())).collect();
        g.unit_join_group(rider, Some(group), true);
        for (o, way) in ways {
            g.units[o].waypoint = way;
        }
    }
    g.unit_convert(rider, u);
    rider
}

// ---------------------------------------------------------------------------------------------
// Spells (req* = PyRequirement, spell* = PyResult, effect* = promotion PyPerTurn)
// ---------------------------------------------------------------------------------------------

/// `reqAddToFleshGolem(caster)`.
fn req_add_to_flesh_golem(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let immortal = g.d.t::<PromotionType>("PROMOTION_IMMORTAL");
    if g.units[caster].has_promotion[immortal] {
        return Some(SpellUnmet::CasterHas(immortal));
    }
    if g.unit_is_immune_to_magic(caster) {
        return Some(SpellUnmet::ImmuneToMagic);
    }
    None
}

/// `spellAddToFleshGolem(caster)`.
fn spell_add_to_flesh_golem(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let pl = g.unit_plot(caster);
    // 'PROMOTION_CHANNELING' is not a type in 0.41: Python gets -1, which matches no promotion.
    let channeling = d.ty::<PromotionType>("PROMOTION_CHANNELING");
    let channeling2 = d.t::<PromotionType>("PROMOTION_CHANNELING2");
    let channeling3 = d.t::<PromotionType>("PROMOTION_CHANNELING3");
    let divine = d.t::<PromotionType>("PROMOTION_DIVINE");
    // The mark of a unit a Font of Rebirth has saved: not the golem.
    let reborn = d.t::<PromotionType>("PROMOTION_REBORN");
    let flesh_golem_class = d.t::<UnitClassType>("UNITCLASS_FLESH_GOLEM");
    let mut golem = None;
    for &u in &g.map.plots[pl].units {
        if p == g.units[u].owner && g.unit_get_unit_class_type(u) == flesh_golem_class {
            golem = Some(u);
        }
    }
    let Some(golem) = golem else { return };
    // FfH: +1 strength (defence strength) if the unit's is higher; here +10 attack (defence)
    // points if its attack (defence) rating is higher (docs/PORTING.md).
    if g.unit_attack_rating(caster) > g.unit_attack_rating(golem) {
        g.unit_change_attack_points(golem, 10);
    }
    if g.unit_defense_rating(caster) > g.unit_defense_rating(golem) {
        g.unit_change_defense_points(golem, 10);
    }
    for prom in d.promotions.keys() {
        if g.units[caster].has_promotion[prom] {
            let info = &d.promotions[prom];
            if info.training.is_none()
                && Some(prom) != channeling
                && prom != channeling2
                && prom != channeling3
                && prom != divine
                && prom != reborn
                && !info.race
                && info.bonus_prereq.is_none()
                && info.promotion_prereq_and != Some(channeling2)
                && info.promotion_prereq_and != Some(channeling3)
                && !info.equipment
            {
                g.unit_copy_promotion(golem, caster, prom);
            }
        }
    }
    let bronze = d.t::<PromotionType>("PROMOTION_BRONZE_WEAPONS");
    let iron = d.t::<PromotionType>("PROMOTION_IRON_WEAPONS");
    if g.units[golem].has_promotion[d.t::<PromotionType>("PROMOTION_MITHRIL_WEAPONS")] {
        g.unit_set_has_promotion(golem, iron, false);
        g.unit_set_has_promotion(golem, bronze, false);
    }
    if g.units[golem].has_promotion[iron] {
        g.unit_set_has_promotion(golem, bronze, false);
    }
    if g.unit_attack_rating(golem) >= 150 {
        trophy_if_human(g, p, "TROPHY_FEAT_FLESH_GOLEM_15");
    }
}

/// `reqAddToFreakShowHuman(caster)`.
fn req_add_to_freak_show_human(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    g.units[caster].race.map(SpellUnmet::CasterHas)
}

/// `reqAddToWolfPack(caster)`.
fn req_add_to_wolf_pack(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let pl = g.unit_plot(caster);
    let wolf_pack = d.t::<UnitType>("UNIT_WOLF_PACK");
    let empower5 = d.t::<PromotionType>("PROMOTION_EMPOWER5");
    for &u in &g.map.plots[pl].units {
        if g.units[u].unit_type == wolf_pack && g.units[u].owner == g.units[caster].owner && !g.units[u].has_promotion[empower5] {
            return None;
        }
    }
    Some(SpellUnmet::Missing(Sought::UnitWithout(wolf_pack, empower5)))
}

/// `spellAddToWolfPack(caster)`.
fn spell_add_to_wolf_pack(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let pl = g.unit_plot(caster);
    let wolf_pack = d.t::<UnitType>("UNIT_WOLF_PACK");
    // Checked from EMPOWER5 down to EMPOWER1: the lowest missing one wins.
    let empower = [
        d.t::<PromotionType>("PROMOTION_EMPOWER5"),
        d.t::<PromotionType>("PROMOTION_EMPOWER4"),
        d.t::<PromotionType>("PROMOTION_EMPOWER3"),
        d.t::<PromotionType>("PROMOTION_EMPOWER2"),
        d.t::<PromotionType>("PROMOTION_EMPOWER1"),
    ];
    let mut valid = true;
    for i in 0..num_units(g, pl) {
        if !valid {
            continue;
        }
        // NULL unit: getUnitType() is -1.
        let Some(u) = plot_unit(g, pl, i) else { continue };
        if g.units[u].unit_type == wolf_pack && g.units[u].owner == g.units[caster].owner {
            let mut prom = None;
            for e in empower {
                if !g.units[u].has_promotion[e] {
                    prom = Some(e);
                }
            }
            if let Some(prom) = prom {
                g.unit_set_has_promotion(u, prom, true);
                valid = false;
            }
        }
    }
}

/// `reqArdor(caster)`. Change from FFH2: its AI-only branch (5 great people) is AI timing, in
/// ffh-ai `world_spells` (docs/PORTING.md).
fn req_ardor(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let player = &g.players[g.units[caster].owner];
    if player.great_people_created == 0 {
        return Some(SpellUnmet::NoGreatPersonYet);
    }
    None
}

/// `spellArdor(caster)`.
fn spell_ardor(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    g.players[p].great_people_created = 0;
    g.players[p].great_people_threshold_modifier = 0;
}

/// `reqArenaBattle(caster)`.
fn req_arena_battle(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let combat = g.unit_get_unit_combat_type(caster);
    let melee = d.t::<UnitCombatType>("UNITCOMBAT_MELEE");
    let recon = d.t::<UnitCombatType>("UNITCOMBAT_RECON");
    let slave = d.t::<UnitClassType>("UNITCLASS_SLAVE");
    if combat == Some(melee) {
        return None;
    }
    if combat == Some(recon) {
        return None;
    }
    if g.unit_get_unit_class_type(caster) == slave {
        return None;
    }
    Some(SpellUnmet::OnlyCombatOrClass(melee, recon, slave))
}

/// `spellArenaBattle(caster)`.
fn spell_arena_battle(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    if let Some(c) = caster_city(g, caster) {
        g.city_change_happiness_timer(c, 3);
    }
    if g.soren_rand_num(100, "Arena Battle") < 50 {
        let xp = g.soren_rand_num(6, "Arena Battle") + 1;
        g.unit_change_experience(caster, xp, -1, false, false, false);
        let p = g.units[caster].owner;
        g.unit_set_damage(caster, 25, Some(p));
        if g.unit_get_unit_class_type(caster) == d.t::<UnitClassType>("UNITCLASS_SLAVE") {
            let (x, y) = xy(g, caster);
            let new_unit = init_unit(g, p, d.t::<UnitType>("UNIT_WARRIOR"), x, y);
            g.unit_convert(new_unit, caster);
        }
    } else {
        g.unit_kill(caster, true, None);
    }
}

/// `reqCallBlizzard(caster)`.
fn req_call_blizzard(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let blizzard = d.t::<FeatureType>("FEATURE_BLIZZARD");
    let ancient_forest = d.t::<FeatureType>("FEATURE_FOREST_ANCIENT");
    let pl = g.unit_plot(caster);
    if g.plot_is_sea_ice(pl) {
        return Some(SpellUnmet::SeaIce);
    }
    if g.map.plots[pl].feature_type == Some(blizzard) {
        return Some(SpellUnmet::FeatureHere(blizzard));
    }
    if g.map.plots[pl].feature_type == Some(ancient_forest) {
        return Some(SpellUnmet::FeatureHere(ancient_forest));
    }
    let (x, y) = xy(g, caster);
    for (_, _, p) in square(g, x, y, 1) {
        // NULL plot: getFeatureType() is -1.
        if p.is_some_and(|p| g.map.plots[p].feature_type == Some(blizzard)) {
            return None;
        }
    }
    Some(SpellUnmet::NoFeatureWithin(blizzard, 1))
}

/// `spellCallBlizzard(caster)`.
fn spell_call_blizzard(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let blizzard = d.t::<FeatureType>("FEATURE_BLIZZARD");
    let tundra = d.t::<TerrainType>("TERRAIN_TUNDRA");
    let (x, y) = xy(g, caster);
    let mut bliz_plot = None;
    for (_, _, p) in square(g, x, y, 1) {
        if let Some(p) = p {
            if g.map.plots[p].feature_type == Some(blizzard) {
                bliz_plot = Some(p);
            }
        }
    }
    if let Some(p) = bliz_plot {
        g.plot_set_feature_type(p, None);
    }
    let pl = g.unit_plot(caster);
    g.plot_set_feature_type(pl, Some(blizzard));
    let cooled = ["TERRAIN_GRASS", "TERRAIN_PLAINS", "TERRAIN_DESERT"].map(|t| Some(d.t::<TerrainType>(t)));
    if cooled.contains(&g.map.plots[pl].terrain_type) {
        // For good: a temporary terrain (Thaw, The Deepening) does not turn it back.
        g.map.plots[pl].real_terrain_type = None;
        g.map.plots[pl].temp_terrain_timer = 0;
        g.plot_set_terrain_type(pl, tundra, true);
    }
}

/// `reqCallForm(caster)`.
fn req_call_form(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    if g.units[caster].summoner.is_none() {
        return Some(SpellUnmet::NoSummoner);
    }
    let p = g.units[caster].owner;
    let pl = g.unit_plot(caster);
    // NULL unit (summoner gone): canMoveInto is false.
    match player_get_unit(g, p, g.units[caster].summoner) {
        Some(u) => need(g.unit_can_move_into(u, pl, false, false, false), SpellUnmet::SummonerCannotEnter),
        None => Some(SpellUnmet::NoSummoner),
    }
}

/// `spellCallForm(caster)`.
fn spell_call_form(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    let pl = g.unit_plot(caster);
    if let Some(u) = player_get_unit(g, p, g.units[caster].summoner) {
        let (x, y) = (g.map.plots[pl].x, g.map.plots[pl].y);
        g.unit_set_xy(u, x, y, false);
    }
}

/// `reqCallOfTheGrave(caster)`.
fn req_call_of_the_grave(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let (x, y) = xy(g, caster);
    let graveyard = d.t::<ImprovementType>("IMPROVEMENT_GRAVEYARD");
    let undead = d.t::<PromotionType>("PROMOTION_UNDEAD");
    for (_, _, pl) in square(g, x, y, 2) {
        let Some(pl) = pl else { continue };
        for &u in &g.map.plots[pl].units {
            let team2 = g.players[g.units[u].owner].team;
            if caster_at_war(g, caster, team2) {
                return None;
            }
            if g.units[u].race == Some(undead) && g.units[u].damage != 0 {
                return None;
            }
            if g.map.plots[pl].improvement_type == Some(graveyard) {
                return None;
            }
        }
    }
    Some(SpellUnmet::Missing(Sought::GraveTarget(2, undead, graveyard)))
}

/// `spellCallOfTheGrave(caster)`.
fn spell_call_of_the_grave(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let (x, y) = xy(g, caster);
    let graveyard = d.t::<ImprovementType>("IMPROVEMENT_GRAVEYARD");
    let undead = d.t::<PromotionType>("PROMOTION_UNDEAD");
    let death = d.t::<DamageType>("DAMAGE_DEATH");
    let wraith = d.t::<UnitType>("UNIT_WRAITH");
    for (_, _, pl) in square(g, x, y, 2) {
        let Some(pl) = pl else { continue };
        // A copy: the cargo of a transport that dies leaves the plot at once. (The Python then met
        // a NULL unit, and the spell stopped.)
        for u in g.map.plots[pl].units.clone() {
            if !g.units.contains(caster) {
                return;
            }
            if !g.units.contains(u) {
                continue;
            }
            let team2 = g.players[g.units[u].owner].team;
            if caster_at_war(g, caster, team2) {
                g.unit_do_damage(u, 40, 100, Some(caster), Some(death), true);
            } else if g.units[u].race == Some(undead) && g.units[u].damage != 0 {
                g.unit_set_damage(u, 0, Some(p));
            }
            if g.map.plots[pl].improvement_type == Some(graveyard) {
                g.plot_set_improvement_type(pl, None);
                let (px, py) = (g.map.plots[pl].x, g.map.plots[pl].y);
                for _ in 0..3 {
                    init_unit(g, p, wraith, px, py);
                }
            }
        }
        // `if bValid: CyEngine().triggerEffect(...)` is graphics only.
    }
}

/// The last unit of class `UNITCLASS_COMMANDER` on the caster's plot owned by the caster's
/// owner (`pCommander` of `reqCommanderJoin` / `spellCommanderJoin`).
fn find_commander(g: &Game, caster: UnitId) -> Option<UnitId> {
    let commander_class = g.d.t::<UnitClassType>("UNITCLASS_COMMANDER");
    let pl = g.unit_plot(caster);
    let mut commander = None;
    for &u in &g.map.plots[pl].units {
        if g.units[caster].owner == g.units[u].owner && g.unit_get_unit_class_type(u) == commander_class {
            commander = Some(u);
        }
    }
    commander
}

/// `reqCommanderJoin(caster)`.
fn req_commander_join(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    let great_commander = g.d.t::<PromotionType>("PROMOTION_GREAT_COMMANDER");
    if g.units[caster].has_promotion[great_commander] {
        return Some(SpellUnmet::CasterHas(great_commander));
    }
    let Some(commander) = find_commander(g, caster) else {
        return Some(SpellUnmet::Missing(Sought::UnitClass(g.d.t::<UnitClassType>("UNITCLASS_COMMANDER"))));
    };
    if g.units[commander].has_casted {
        return Some(SpellUnmet::CommanderHasCast);
    }
    // FfH: strength above 5 (docs/PORTING.md; AI-only: docs/AI_ONLY_RULES.md, A2).
    if !g.players[p].human && g.unit_rating(caster) <= 50 {
        return Some(SpellUnmet::AiOnly);
    }
    None
}

/// `spellCommanderJoin(caster)`.
fn spell_commander_join(g: &mut Game, caster: UnitId, _call: &PyCall) {
    if let Some(commander) = find_commander(g, caster) {
        g.unit_set_has_promotion(commander, g.d.t::<PromotionType>("PROMOTION_GOLEM"), true);
        g.unit_use_up(commander, false);
    }
}

/// `spellCommanderJoinDecius(caster)`.
fn spell_commander_join_decius(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let decius = g.d.t::<UnitType>("UNIT_DECIUS");
    let pl = g.unit_plot(caster);
    let mut commander = None;
    for &u in &g.map.plots[pl].units {
        if g.units[caster].owner == g.units[u].owner && g.units[u].unit_type == decius {
            commander = Some(u);
        }
    }
    if let Some(commander) = commander {
        // The scenario counter remembers Decius' unit type index.
        g.units[caster].scenario_counter = decius.idx() as i32;
        g.unit_set_has_promotion(commander, g.d.t::<PromotionType>("PROMOTION_GOLEM"), true);
        g.unit_use_up(commander, false);
    }
}

/// `spellCommanderSplit(caster)`.
fn spell_commander_split(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let mut commander = d.t::<UnitType>("UNIT_COMMANDER");
    let decius = d.t::<UnitType>("UNIT_DECIUS");
    if g.units[caster].scenario_counter == decius.idx() as i32 {
        commander = decius;
        g.units[caster].scenario_counter = -1;
    }
    let (x, y) = xy(g, caster);
    init_unit(g, p, commander, x, y);
}

/// Why a human with a city takes no other under One City Challenge (`player_barred_from_cities`;
/// not in FFH2, whose spells did not ask the option).
const ONE_CITY: SpellUnmet = SpellUnmet::GameOption(GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE);

/// `reqConvertCityBasium(caster)`.
fn req_convert_city_basium(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    // NULL city: getOwner() is -1, never the caster's owner.
    let p = g.units[caster].owner;
    match caster_city(g, caster) {
        Some(c) if g.cities[c].owner == p => Some(SpellUnmet::InOwnCity),
        Some(_) => need(!g.player_barred_from_cities(p), ONE_CITY),
        None => None,
    }
}

/// `spellConvertCityBasium(caster)`.
fn spell_convert_city_basium(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(c) = caster_city(g, caster) else { return };
    let p = g.units[caster].owner;
    g.player_acquire_city(p, c, false, false, true);
    // acquireCity replaces the city: Python fetches it again from the plot.
    if let Some(c) = caster_city(g, caster) {
        g.city_change_culture(c, p, 300, true, true);
    }
}

/// `reqConvertCityRantine(caster)`.
fn req_convert_city_rantine(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let barbarian = g.barbarian_player();
    // NULL city: getOwner() is -1, which is not the barbarian player.
    let Some(c) = caster_city(g, caster) else { return Some(SpellUnmet::NotInCity) };
    if g.cities[c].owner == g.units[caster].owner {
        return Some(SpellUnmet::InOwnCity);
    }
    if g.cities[c].owner != barbarian {
        return Some(SpellUnmet::NotBarbarianCity);
    }
    if g.player_barred_from_cities(g.units[caster].owner) {
        return Some(ONE_CITY);
    }
    let pl = g.unit_plot(caster);
    for &u in &g.map.plots[pl].units {
        if g.units[u].owner == barbarian && g.unit_rating(u) > g.unit_rating(caster) {
            return Some(SpellUnmet::StrongerBarbarianOnPlot);
        }
    }
    None
}

/// `spellConvertCityRantine(caster)`.
fn spell_convert_city_rantine(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(c) = caster_city(g, caster) else { return };
    let p = g.units[caster].owner;
    // Change from FFH2 (the owner's rule, 2026-12-19): converting a True Wonder stronghold
    // consumes Rantine; a plain barbarian city is converted as before. Read before the
    // acquisition, which replaces the city.
    let stronghold = g.city_is_stronghold(c);
    g.player_acquire_city(p, c, false, false, true);
    if stronghold && g.units.contains(caster) {
        // For good, also when he is immortal.
        g.units[caster].immortal = 0;
        g.unit_kill(caster, true, None);
    }
}

/// `spellCreateBatteringRam(caster)`.
fn spell_create_battering_ram(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let pl = g.unit_plot(caster);
    g.plot_set_feature_type(pl, None);
}

/// Body of `reqCreateDenBear` / `reqCreateDenLion` (identical but for the improvement).
fn req_create_den(g: &Game, caster: UnitId, den: &str) -> Option<SpellUnmet> {
    if g.is_option(GameOptionType::GAMEOPTION_NO_LAIRS) {
        return Some(SpellUnmet::GameOption(GameOptionType::GAMEOPTION_NO_LAIRS));
    }
    let improvement = g.d.t::<ImprovementType>(den);
    if g.units[caster].damage > 0 {
        return Some(SpellUnmet::CasterDamaged);
    }
    let pl = g.unit_plot(caster);
    if g.plot_is_owned(pl) {
        return Some(SpellUnmet::PlotOwned);
    }
    if num_units(g, pl) != 1 {
        return Some(SpellUnmet::NotAloneOnPlot);
    }
    if let Some(existing) = g.map.plots[pl].improvement_type {
        return Some(SpellUnmet::ImprovementHere(existing));
    }
    // Python quirk: passes the caster's *player* id as the team (C++ reads it as TeamTypes;
    // player and team slots have the same count, so the index is valid).
    let team = TeamId(g.units[caster].owner.0);
    if !g.plot_can_have_improvement(pl, improvement, Some(team), true) {
        return Some(SpellUnmet::CannotHaveImprovement(improvement));
    }
    let (x, y) = (g.map.plots[pl].x, g.map.plots[pl].y);
    for (_, _, p2) in square(g, x, y, 4) {
        if p2.is_some_and(|p2| g.map.plots[p2].improvement_type == Some(improvement)) {
            return Some(SpellUnmet::ImprovementWithin(improvement, 4));
        }
    }
    // Not in FFH2: the animal steps aside for the wild one. With no plot to step to, it stayed its
    // owner's and only the den appeared.
    let water = g.plot_is_water(pl);
    if !square(g, x, y, 1).into_iter().any(|(_, _, p2)| p2.is_some_and(|p2| is_clear_plot(g, p2, water))) {
        return Some(SpellUnmet::NoClearPlotBeside);
    }
    None
}

/// Body of `spellCreateDenBear` / `spellCreateDenLion` (identical but for the types).
fn spell_create_den(g: &mut Game, caster: UnitId, den: &str, animal: &str) {
    let d = g.d;
    let pl = g.unit_plot(caster);
    let improvement = d.t::<ImprovementType>(den);
    let unit = d.t::<UnitType>(animal);
    g.plot_set_improvement_type(pl, Some(improvement));
    if let Some(p2) = find_clear_plot(g, None, pl) {
        let (x2, y2) = (g.map.plots[p2].x, g.map.plots[p2].y);
        g.unit_set_xy(caster, x2, y2, false);
        let barbarian = g.barbarian_player();
        let (x, y) = (g.map.plots[pl].x, g.map.plots[pl].y);
        let new_unit = init_unit(g, barbarian, unit, x, y);
        g.unit_convert(new_unit, caster);
    }
}

/// `reqCreateDenBear(caster)`.
fn req_create_den_bear(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    req_create_den(g, caster, "IMPROVEMENT_BEAR_DEN")
}

/// `spellCreateDenBear(caster)`.
fn spell_create_den_bear(g: &mut Game, caster: UnitId, _call: &PyCall) {
    spell_create_den(g, caster, "IMPROVEMENT_BEAR_DEN", "UNIT_BEAR");
}

/// `reqCreateDenLion(caster)`.
fn req_create_den_lion(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    req_create_den(g, caster, "IMPROVEMENT_LION_DEN")
}

/// `spellCreateDenLion(caster)`.
fn spell_create_den_lion(g: &mut Game, caster: UnitId, _call: &PyCall) {
    spell_create_den(g, caster, "IMPROVEMENT_LION_DEN", "UNIT_LION");
}

/// Does ship `caster`, with a Skeleton Crew (+1 cargo space), lack the free space to give it up for a
/// crew with `less` space than a normal one? Loaded or not: a Galley, with no space of its own, has
/// none to give Longshoremen. FFH2 asked only that Longshoremen have one free space.
fn crew_strands_cargo(g: &Game, caster: UnitId, less: i32) -> bool {
    let skeleton_crew = g.d.t::<PromotionType>("PROMOTION_SKELETON_CREW");
    g.units[caster].has_promotion[skeleton_crew]
        && g.unit_cargo_space_available(caster, None, Some(DomainType::DOMAIN_LAND)) < 1 + less
}

/// `reqCrewBuccaneers(caster)`.
fn req_crew_buccaneers(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let buccaneers = d.t::<PromotionType>("PROMOTION_BUCCANEERS");
    if g.units[caster].has_promotion[buccaneers] {
        return Some(SpellUnmet::CasterHas(buccaneers));
    }
    // maxMoves() is in MOVE_DENOMINATOR units, so this only excludes immobile units.
    if g.unit_max_moves(caster) <= 1 {
        return Some(SpellUnmet::CannotMove);
    }
    if !g.unit_can_fight(caster) {
        return Some(SpellUnmet::CannotFight);
    }
    if crew_strands_cargo(g, caster, 0) {
        return Some(SpellUnmet::NoCargoSpace);
    }
    if !g.players[g.units[caster].owner].human {
        let unit = g.units[caster].unit_type;
        if unit != d.t::<UnitType>("UNIT_FRIGATE") && unit != d.t::<UnitType>("UNIT_MAN_O_WAR") {
            return Some(SpellUnmet::AiOnly);
        }
    }
    None
}

/// `reqCrewLongshoremen(caster)`.
fn req_crew_longshoremen(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let longshoremen = d.t::<PromotionType>("PROMOTION_LONGSHOREMEN");
    if g.units[caster].has_promotion[longshoremen] {
        return Some(SpellUnmet::CasterHas(longshoremen));
    }
    if g.unit_cargo_space_available(caster, None, Some(DomainType::DOMAIN_LAND)) == 0 || crew_strands_cargo(g, caster, 1) {
        return Some(SpellUnmet::NoCargoSpace);
    }
    if !g.unit_can_fight(caster) {
        return Some(SpellUnmet::CannotFight);
    }
    if !g.players[g.units[caster].owner].human {
        let unit = g.units[caster].unit_type;
        if unit != d.t::<UnitType>("UNIT_GALLEY") && unit != d.t::<UnitType>("UNIT_CARAVEL") {
            return Some(SpellUnmet::AiOnly);
        }
    }
    None
}

/// `reqCrewNormalCrew(caster)`.
fn req_crew_normal_crew(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let buccaneers = d.t::<PromotionType>("PROMOTION_BUCCANEERS");
    let skeleton_crew = d.t::<PromotionType>("PROMOTION_SKELETON_CREW");
    let longshoremen = d.t::<PromotionType>("PROMOTION_LONGSHOREMEN");
    let has = |p: PromotionType| g.units[caster].has_promotion[p];
    if !has(buccaneers) && !has(skeleton_crew) && !has(longshoremen) {
        return Some(SpellUnmet::CasterLacksAny(buccaneers, skeleton_crew, longshoremen));
    }
    if crew_strands_cargo(g, caster, 0) {
        return Some(SpellUnmet::NoCargoSpace);
    }
    if !g.players[g.units[caster].owner].human {
        return Some(SpellUnmet::AiOnly);
    }
    None
}

/// `reqCrewSkeletonCrew(caster)`.
fn req_crew_skeleton_crew(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let skeleton_crew = d.t::<PromotionType>("PROMOTION_SKELETON_CREW");
    if g.units[caster].has_promotion[skeleton_crew] {
        return Some(SpellUnmet::CasterHas(skeleton_crew));
    }
    if !g.unit_can_fight(caster) {
        return Some(SpellUnmet::CannotFight);
    }
    if !g.players[g.units[caster].owner].human {
        let unit = g.units[caster].unit_type;
        if unit != d.t::<UnitType>("UNIT_QUEEN_OF_THE_LINE")
            && unit != d.t::<UnitType>("UNIT_TRIREME")
            && unit != d.t::<UnitType>("UNIT_GALLEON")
        {
            return Some(SpellUnmet::AiOnly);
        }
    }
    None
}

/// Body of `reqCrush` / `reqPillarofFire` (identical): some plot within 2 has units, all of
/// them at war with the caster's team.
fn req_enemy_only_plot_within_2(g: &Game, caster: UnitId) -> Option<SpellUnmet> {
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 2) {
        let Some(pl) = pl else { continue };
        let mut enemy = false;
        let mut neutral = false;
        for &u in &g.map.plots[pl].units {
            if caster_at_war(g, caster, g.unit_get_team(u)) {
                enemy = true;
            } else {
                neutral = true;
            }
        }
        if enemy && !neutral {
            return None;
        }
    }
    Some(SpellUnmet::Missing(Sought::EnemyOnlyPlot(2)))
}

/// `reqCrush(caster)`.
fn req_crush(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    req_enemy_only_plot_within_2(g, caster)
}

/// The plot `caster`'s Crush strikes: within 2, holding only units at war with it, the most of them
/// (the first in scan order on a tie). The AI values the cast there (ffh-ai `magic.rs`).
pub fn crush_target(g: &Game, caster: UnitId) -> Option<PlotIdx> {
    best_enemy_only_plot(g, caster, |_| 10)
}

/// The plot `caster`'s Pillar of Fire strikes: as [`crush_target`], but the highest sum of half their
/// ratings (FfH: 5 x strength, docs/PORTING.md).
pub fn pillar_of_fire_target(g: &Game, caster: UnitId) -> Option<PlotIdx> {
    best_enemy_only_plot(g, caster, |u| g.unit_rating(u) / 2)
}

/// Of the plots within 2 of `caster` whose units are all at war with it, the one whose units' `worth`
/// adds up highest, above 0 (the first in scan order on a tie).
fn best_enemy_only_plot(g: &Game, caster: UnitId, worth: impl Fn(UnitId) -> i32) -> Option<PlotIdx> {
    let (x, y) = xy(g, caster);
    let mut best_value = 0;
    let mut best_plot = None;
    for (_, _, pl) in square(g, x, y, 2) {
        // NULL plot: no units, value 0.
        let Some(pl) = pl else { continue };
        let mut neutral = false;
        let mut value = 0;
        for &u in &g.map.plots[pl].units {
            if caster_at_war(g, caster, g.unit_get_team(u)) {
                value += worth(u);
            } else {
                neutral = true;
            }
        }
        if value > best_value && !neutral {
            best_value = value;
            best_plot = Some(pl);
        }
    }
    best_plot
}

/// `spellCrush(caster)`.
fn spell_crush(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let physical = g.d.t::<DamageType>("DAMAGE_PHYSICAL");
    let best_plot = crush_target(g, caster);
    if let Some(pl) = best_plot {
        g.plot_do_damage(pl, 50, 75, Some(caster), Some(physical), true);
        // CyEngine().triggerEffect(EFFECT_CRUSH) is graphics only.
    }
}

/// `reqDeclareNationality(caster)`.
fn req_declare_nationality(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let p = g.units[caster].owner;
    if !g.players[p].human {
        let ai = g.units[caster].ai_type;
        if ai == Some(UnitAIType::UNITAI_PIRATE_SEA) || ai == Some(UnitAIType::UNITAI_ANIMAL) {
            return Some(SpellUnmet::AiOnly);
        }
        if g.units[caster].has_promotion[d.t::<PromotionType>("PROMOTION_HIDDEN")]
            || g.units[caster].has_promotion[d.t::<PromotionType>("PROMOTION_INVISIBLE")]
        {
            return Some(SpellUnmet::AiOnly);
        }
        if g.player_is_barbarian(p) {
            return Some(SpellUnmet::AiOnly);
        }
    }
    None
}

/// `reqDestroyUndead(caster)`.
fn req_destroy_undead(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let undead = g.d.t::<PromotionType>("PROMOTION_UNDEAD");
    let p = g.units[caster].owner;
    let team = g.players[p].team;
    // An AI player's caster also needs the undead unit at war with it: one it found that is
    // not makes the refusal the AI's.
    let mut found = false;
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        for &u in &g.map.plots[pl].units {
            if g.units[u].race == Some(undead) {
                if g.players[p].human {
                    return None;
                }
                let team2 = g.players[g.units[u].owner].team;
                if g.teams[team2].at_war[team] {
                    return None;
                }
                found = true;
            }
        }
    }
    Some(if found { SpellUnmet::AiOnly } else { SpellUnmet::Missing(Sought::Race(undead, 1)) })
}

/// `spellDestroyUndead(caster)`.
fn spell_destroy_undead(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let undead = g.d.t::<PromotionType>("PROMOTION_UNDEAD");
    let holy = g.d.t::<DamageType>("DAMAGE_HOLY");
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        // A copy: the war it starts moves units off the plot, and cargo dies with its transport.
        for u in g.map.plots[pl].units.clone() {
            if !g.units.contains(caster) {
                return;
            }
            if g.units.contains(u) && g.units[u].race == Some(undead) {
                g.unit_do_damage(u, 30, 100, Some(caster), Some(holy), true);
            }
        }
    }
}

/// `reqDispelMagic(caster)`: only dispellable unit promotions; mana spheres are fixed.
fn req_dispel_magic(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let spell = g.d.t::<SpellType>("SPELL_DISPEL_MAGIC");
    need(g.unit_can_dispel(caster, spell), SpellUnmet::Missing(Sought::Dispellable(g.d.spells[spell].range)))
}

/// `reqDisrupt(caster)`.
fn req_disrupt(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    // NULL city: getTeam() is NO_TEAM, never the caster's team.
    match caster_city(g, caster) {
        Some(c) => need(g.unit_get_team(caster) != g.city_team(c), SpellUnmet::InTeamCity),
        None => None,
    }
}

/// `spellDisrupt(caster)`.
fn spell_disrupt(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(c) = caster_city(g, caster) else { return };
    let p = g.units[caster].owner;
    let p2 = g.cities[c].owner;
    g.city_change_hurry_anger_timer(c, 2);
    let rnd = g.soren_rand_num(3, "Disrupt");
    // Change from FFH2: it takes no more culture than is left (stored times 100). FFH2 went below 0,
    // a debt that stayed with the city.
    let loss = (100 * rnd).min(g.cities[c].culture[p2]).max(0);
    if loss != 0 {
        g.city_change_culture_times100(c, p2, -loss, true, true);
    }
    // Change from FFH2: the conversion is a flip from culture, so "No City Flipping From
    // Culture" stops it too (the culture loss and the anger stay; docs/PORTING.md). A True
    // Wonder stronghold never flips: it changes hands only by capture (docs/CARDS.md, section 1).
    // Nor does any city to a human with a city under One City Challenge.
    if g.city_culture(c, p2) < 1
        && !g.is_option(GameOptionType::GAMEOPTION_NO_CITY_FLIPPING)
        && !g.city_is_stronghold(c)
        && !g.player_barred_from_cities(p)
    {
        g.player_acquire_city(p, c, false, false, true);
        g.players[p2].ai_attitude_extra[p] -= 4;
    }
}

/// `reqDivineRetribution(caster)`. Change from FFH2: its only condition was AI-only (at war with
/// two teams); it is AI timing, in ffh-ai `world_spells` (docs/PORTING.md).
fn req_divine_retribution(_g: &Game, _caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    None
}

/// `spellDivineRetribution(caster)`.
fn spell_divine_retribution(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let demon = g.d.t::<PromotionType>("PROMOTION_DEMON");
    let undead = g.d.t::<PromotionType>("PROMOTION_UNDEAD");
    let holy = g.d.t::<DamageType>("DAMAGE_HOLY");
    for p in g.player_ids() {
        if g.players[p].alive {
            for u in py_unit_list(g, p) {
                if !g.units.contains(u) || !g.units.contains(caster) {
                    continue;
                }
                let race = g.units[u].race;
                if race == Some(demon) || race == Some(undead) {
                    g.unit_do_damage(u, 50, 100, Some(caster), Some(holy), false);
                }
            }
        }
    }
}

/// `reqDomination(caster)`.
fn req_domination(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    let resist_max = if g.players[p].human { 95 } else { 20 };
    let spell = g.d.t::<SpellType>("SPELL_DOMINATION");
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        for &u in &g.map.plots[pl].units {
            // (City guards, docs/SIEGES.md, are never converted.)
            if g.unit_is_alive(u)
                && !g.units[u].death_delay
                && !g.unit_is_city_guard(u)
                && caster_at_war(g, caster, g.unit_get_team(u))
                && g.unit_get_resist_chance(u, caster, spell) <= resist_max
            {
                return None;
            }
        }
    }
    Some(SpellUnmet::Missing(Sought::Resistible(1, resist_max)))
}

/// `new_unit`, converted from `old` onto the caster's plot, where it cannot stand (a sea animal on
/// land): it goes to the nearest plot of its domain, once `old` has left the one it was on. (The jump
/// kills a unit no plot takes.) A land unit taken from a ship at sea stays aboard, or in boats.
fn converted_to_its_domain(g: &mut Game, new_unit: UnitId, old: UnitId) {
    if !g.units.contains(new_unit) || g.unit_taken_may_stay(new_unit) {
        return;
    }
    if g.units.contains(old) {
        g.unit_do_delayed_death(old);
    }
    g.unit_jump_to_nearest_valid_plot(new_unit);
}

/// `spellDomination(caster)`.
fn spell_domination(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let spell = d.t::<SpellType>("SPELL_DOMINATION");
    let p = g.units[caster].owner;
    let resist_max = if g.players[p].human { 95 } else { 20 };
    let mut best_value = 0;
    let mut best_unit = None;
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        for &u in &g.map.plots[pl].units {
            // (City guards, docs/SIEGES.md, are never converted.)
            if g.unit_is_alive(u) && !g.units[u].death_delay && !g.unit_is_city_guard(u) && caster_at_war(g, caster, g.unit_get_team(u)) {
                let resist = g.unit_get_resist_chance(u, caster, spell);
                if resist <= resist_max {
                    // FfH: 10 x strength; its rating (docs/PORTING.md).
                    let value = g.unit_rating(u) + (100 - resist);
                    if value > best_value {
                        best_value = value;
                        best_unit = Some(u);
                    }
                }
            }
        }
    }
    let Some(best) = best_unit else { return };
    let pl = g.unit_plot(caster);
    if !g.unit_is_resisted(best, caster, spell) {
        let (px, py) = (g.map.plots[pl].x, g.map.plots[pl].y);
        let unit_type = g.units[best].unit_type;
        let new_unit = init_unit(g, p, unit_type, px, py);
        g.unit_convert(new_unit, best);
        g.unit_change_immobile_timer(new_unit, 1);
        converted_to_its_domain(g, new_unit, best);
    } else {
        g.unit_set_has_promotion(caster, d.t::<PromotionType>("PROMOTION_MIND3"), false);
    }
}

/// `reqEarthquake(caster)`.
fn req_earthquake(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    if !g.players[p].human {
        let team = g.players[p].team;
        let (x, y) = xy(g, caster);
        for (_, _, pl) in square(g, x, y, 1) {
            // NULL plot: isOwned() is false.
            let Some(owner2) = pl.and_then(|pl| g.map.plots[pl].owner) else { continue };
            let team2 = g.players[owner2].team;
            if !g.teams[team2].at_war[team] {
                return Some(SpellUnmet::AiOnly);
            }
        }
    }
    None
}

/// `spellEarthquake(caster)`.
fn spell_earthquake(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        if g.map.plots[pl].plot_city.is_some() || g.map.plots[pl].improvement_type.is_some() {
            if let Some(owner2) = g.map.plots[pl].owner {
                g.cf_start_war(p, owner2, WarPlanType::WARPLAN_TOTAL);
            }
        }
        if let Some(c) = g.map.plots[pl].plot_city {
            // A stronghold's Wonder building always survives, and could not be built again.
            let wonder = g.cities[c].wonder.and_then(|w| crate::deck::wonder_building(d, w));
            // Nor does the mark of an Infernal city fall, as in a city fire: nothing restores it.
            let demon = d.t::<BuildingType>("BUILDING_DEMONIC_CITIZENS");
            for b in d.buildings.keys() {
                let rnd = g.soren_rand_num(100, "Bob");
                if d.buildings[b].conquest_probability != 100 && wonder != Some(b) && b != demon && rnd <= 25 {
                    g.city_set_num_real_building(c, b, 0);
                }
            }
        }
        for i in 0..num_units(g, pl) {
            // NULL unit: isFlying() is false and setFortifyTurns is a no-op.
            if let Some(u) = plot_unit(g, pl, i) {
                if !g.unit_is_flying(u) {
                    g.unit_set_fortify_turns(u, 0);
                }
            }
        }
        let rnd = g.soren_rand_num(100, "Bob");
        if rnd <= 25 {
            if let Some(imp) = g.map.plots[pl].improvement_type {
                if !d.improvements[imp].permanent {
                    g.plot_set_improvement_type(pl, None);
                }
            }
        }
    }
}

/// `spellEnterPortal(caster)`.
fn spell_enter_portal(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let pl = g.unit_plot(caster);
    let (x, y) = (g.map.plots[pl].portal_exit_x, g.map.plots[pl].portal_exit_y);
    // Python looks the exit plot up but tests `pPlot.isNone()` -- the caster's own plot, which
    // is never None -- so the caster always moves.
    g.unit_set_xy(caster, x, y, false);
}

/// `spellEntertain(caster)`.
fn spell_entertain(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(c) = caster_city(g, caster) else { return };
    let p = g.units[caster].owner;
    let p2 = g.cities[c].owner;
    if p != p2 {
        // CvPlayer::changeGold only adds UI side effects to the member update.
        let gold = py_div(g.cities[c].population, 2) + 1;
        g.players[p].gold += gold;
        g.players[p2].gold -= gold;
    }
    g.city_change_happiness_timer(c, 2);
}

/// `reqEscape(caster)`.
fn req_escape(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    if p == g.barbarian_player() {
        return Some(SpellUnmet::Barbarian);
    }
    if !g.players[p].human && g.units[caster].damage >= 50 {
        return Some(SpellUnmet::AiOnly);
    }
    None
}

/// `reqExploreLair(caster)`.
fn req_explore_lair(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    if g.unit_is_only_defensive(caster) {
        return Some(SpellUnmet::OnlyDefensive);
    }
    let siege = d.t::<UnitCombatType>("UNITCOMBAT_SIEGE");
    if g.unit_get_unit_combat_type(caster) == Some(siege) {
        return Some(SpellUnmet::UnitCombat(siege));
    }
    if g.unit_is_barbarian(caster) {
        return Some(SpellUnmet::Barbarian);
    }
    if g.units[caster].duration > 0 {
        return Some(SpellUnmet::Summoned);
    }
    let special = g.unit_get_special_unit_type(caster);
    let spell_unit = d.t::<SpecialUnitType>("SPECIALUNIT_SPELL");
    if special == Some(spell_unit) {
        return Some(SpellUnmet::SpecialUnit(spell_unit));
    }
    let bird = d.t::<SpecialUnitType>("SPECIALUNIT_BIRD");
    if special == Some(bird) {
        return Some(SpellUnmet::SpecialUnit(bird));
    }
    let pl = g.unit_plot(caster);
    if !g.plot_is_water(pl) {
        let barbarian_team = g.players[g.barbarian_player()].team;
        if !caster_at_war(g, caster, barbarian_team) {
            return Some(SpellUnmet::NotAtWarWithBarbarians);
        }
    }
    None
}

/// Tail of `spellExploreLair` / `spellExploreLairEpic`: maybe destroy the lair, end the moves,
/// one experience point.
fn explore_lair_finish(g: &mut Game, caster: UnitId, pl: PlotIdx, destroy_lair: i32) {
    if destroy_lair > g.soren_rand_num(100, "Explore Lair") {
        g.plot_set_improvement_type(pl, None);
    }
    g.unit_finish_moves(caster);
    g.unit_change_experience(caster, 1, -1, false, false, false);
}

/// `spellExploreLair(caster)` (ffh/lairs.rs).
fn spell_explore_lair(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let pl = g.unit_plot(caster);
    let destroy_lair = g.lair_explore(caster, false);
    explore_lair_finish(g, caster, pl, destroy_lair);
}

/// `spellExploreLairEpic(caster)` (ffh/lairs.rs).
fn spell_explore_lair_epic(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let pl = g.unit_plot(caster);
    let destroy_lair = g.lair_explore(caster, true);
    explore_lair_finish(g, caster, pl, destroy_lair);
}

/// `reqFeast(caster)`.
fn req_feast(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    // NULL city: getPopulation() is -1.
    match caster_city(g, caster) {
        Some(c) => need(g.cities[c].population >= 3, SpellUnmet::CityPopulationBelow(3)),
        None => Some(SpellUnmet::NotInCity),
    }
}

/// `spellFeast(caster)`.
fn spell_feast(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(c) = caster_city(g, caster) else { return };
    let xp = g.cities[c].population - 2;
    g.unit_change_experience(caster, xp, -1, false, false, false);
    g.city_change_hurry_anger_timer(c, 3);
}

/// `reqFeed(caster)`.
fn req_feed(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let damage = g.units[caster].damage;
    if damage == 0 {
        return Some(SpellUnmet::CasterUndamaged);
    }
    if g.plot_siege_turns(g.unit_plot(caster)) > 0 {
        return Some(SpellUnmet::NoHealingHere);
    }
    if !g.players[g.units[caster].owner].human && damage < 20 {
        return Some(SpellUnmet::AiOnly);
    }
    None
}

/// `spellFeed(caster)`.
fn spell_feed(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    let damage = g.units[caster].damage - 20;
    g.unit_set_damage(caster, damage, Some(p));
    let bloodpet = g.d.t::<UnitType>("UNIT_BLOODPET");
    let pl = g.unit_plot(caster);
    let mut victim: Option<UnitId> = None;
    for &u in &g.map.plots[pl].units {
        // (Not one fed on already, there until its delayed death.)
        if g.units[u].owner == p
            && g.units[u].unit_type == bloodpet
            && !g.units[u].death_delay
            && victim.is_none_or(|v| g.units[v].level > g.units[u].level)
        {
            victim = Some(u);
        }
    }
    if let Some(v) = victim {
        // Change from FFH2: used up, so it is final, also for an immortal one (docs/PORTING.md).
        g.units[v].immortal = 0;
        // Python passes player 0 as the killer.
        g.unit_kill(v, true, Some(PlayerId(0)));
    }
}

/// `reqForTheHorde(caster)`. Change from FFH2: its AI-only branch (the barbarians have 60 units) is
/// AI timing, in ffh-ai `world_spells` (docs/PORTING.md).
fn req_for_the_horde(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let barbarian = g.barbarian_player();
    if caster_at_war(g, caster, g.players[barbarian].team) {
        return Some(SpellUnmet::AtWarWithBarbarians);
    }
    if g.players[barbarian].num_units() == 0 {
        return Some(SpellUnmet::NoBarbarianUnits);
    }
    None
}

/// `spellForTheHorde(caster)`.
fn spell_for_the_horde(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let hero = g.d.t::<PromotionType>("PROMOTION_HERO");
    let orc = g.d.t::<PromotionType>("PROMOTION_ORC");
    let p = g.units[caster].owner;
    let barbarian = g.barbarian_player();
    for u in py_unit_list(g, barbarian) {
        if !g.units.contains(u) {
            continue;
        }
        if g.units[u].race == Some(orc) && !g.units[u].has_promotion[hero] && g.soren_rand_num(100, "Bob") < 50 {
            let pl = g.unit_plot(u);
            // range(pPlot.getNumUnits(), -1, -1): the first index is one past the end.
            for i in (0..=num_units(g, pl)).rev() {
                // NULL unit: isHiddenNationality() is false.
                let Some(lu) = plot_unit(g, pl, i) else { continue };
                if g.unit_is_hidden_nationality(lu) {
                    // cf.findClearPlot(pLoopUnit, -1): the plot argument is unused with a unit.
                    if let Some(np) = g.cf_find_clear_plot(Some(lu), pl) {
                        let (nx, ny) = (g.map.plots[np].x, g.map.plots[np].y);
                        g.unit_set_xy(lu, nx, ny, false);
                    }
                }
            }
            let unit_type = g.units[u].unit_type;
            let (x, y) = xy(g, u);
            let new_unit = init_unit(g, p, unit_type, x, y);
            g.unit_convert(new_unit, u);
        }
    }
}

/// `reqFormWolfPack(caster)`.
fn req_form_wolf_pack(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let wolf = g.d.t::<UnitType>("UNIT_WOLF");
    let pl = g.unit_plot(caster);
    let count = g.map.plots[pl]
        .units
        .iter()
        .filter(|&&u| g.units[u].unit_type == wolf && g.units[u].owner == g.units[caster].owner)
        .count();
    need(count >= 2, SpellUnmet::Missing(Sought::Units(wolf, 2)))
}

/// `spellFormWolfPack(caster)`.
fn spell_form_wolf_pack(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let wolf = d.t::<UnitType>("UNIT_WOLF");
    let pl = g.unit_plot(caster);
    let mut wolf2 = None;
    for &u in &g.map.plots[pl].units {
        if g.units[u].unit_type == wolf && g.units[u].owner == g.units[caster].owner && u != caster {
            wolf2 = Some(u);
        }
    }
    if let Some(wolf2) = wolf2 {
        let p = g.units[caster].owner;
        let (x, y) = xy(g, caster);
        let new_unit = init_unit(g, p, d.t::<UnitType>("UNIT_WOLF_PACK"), x, y);
        let xp = g.units[caster].experience + g.units[wolf2].experience;
        g.unit_set_experience(new_unit, xp, -1);
        // (Both are used up: final, also for an immortal wolf. Python passes player 0 as the killer.)
        for wolf in [caster, wolf2] {
            g.units[wolf].immortal = 0;
            g.unit_kill(wolf, true, Some(PlayerId(0)));
        }
    }
}

/// The unit qualifies for `reqGiftVampirism` / `spellGiftVampirism`: (level >= 6, Moroi at
/// level >= 4) for an alive unit of the caster's owner without Vampire.
fn vampirism_candidate(g: &Game, caster: UnitId, u: UnitId) -> Option<(bool, bool)> {
    let d = g.d;
    let unit = &g.units[u];
    if g.unit_is_alive(u) && unit.owner == g.units[caster].owner && !unit.has_promotion[d.t::<PromotionType>("PROMOTION_VAMPIRE")] {
        Some((unit.level >= 6, unit.level >= 4 && unit.unit_type == d.t::<UnitType>("UNIT_MOROI")))
    } else {
        None
    }
}

/// `reqGiftVampirism(caster)`.
fn req_gift_vampirism(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let pl = g.unit_plot(caster);
    for &u in &g.map.plots[pl].units {
        if let Some((level6, moroi4)) = vampirism_candidate(g, caster, u) {
            if level6 || moroi4 {
                return None;
            }
        }
    }
    let d = g.d;
    Some(SpellUnmet::Missing(Sought::VampirismCandidate(d.t::<PromotionType>("PROMOTION_VAMPIRE"), d.t::<UnitType>("UNIT_MOROI"))))
}

/// `spellGiftVampirism(caster)`.
fn spell_gift_vampirism(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let vampire = g.d.t::<PromotionType>("PROMOTION_VAMPIRE");
    let pl = g.unit_plot(caster);
    for i in 0..num_units(g, pl) {
        // NULL unit: isAlive() is false.
        let Some(u) = plot_unit(g, pl, i) else { continue };
        if let Some((level6, moroi4)) = vampirism_candidate(g, caster, u) {
            if level6 {
                g.unit_set_has_promotion(u, vampire, true);
            }
            if moroi4 {
                g.unit_set_has_promotion(u, vampire, true);
            }
        }
    }
}

/// `spellGiveHammerToCraftsman(caster)`.
fn spell_give_hammer_to_craftsman(g: &mut Game, caster: UnitId, _call: &PyCall) {
    if let Some(c) = caster_city(g, caster) {
        g.city_change_free_specialist_count(c, g.d.t::<SpecialistType>("SPECIALIST_ENGINEER"), 1);
    }
}

/// `reqHastursRazor(caster)`.
fn req_hasturs_razor(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    // An AI player's caster needs a damaged unit of its own: another's found makes the refusal
    // the AI's.
    let mut found = false;
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        for &u in &g.map.plots[pl].units {
            if g.units[u].damage > 0 {
                if g.players[p].human {
                    return None;
                }
                if g.units[u].owner == p {
                    return None;
                }
                found = true;
            }
        }
    }
    Some(if found { SpellUnmet::AiOnly } else { SpellUnmet::Missing(Sought::Damaged(1)) })
}

/// `spellHastursRazor(caster)`.
fn spell_hasturs_razor(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    let (x, y) = xy(g, caster);
    let plots = square(g, x, y, 1);
    let mut list_damage = Vec::new();
    for &(_, _, pl) in &plots {
        if let Some(pl) = pl {
            for &u in &g.map.plots[pl].units {
                list_damage.push(g.units[u].damage);
            }
        }
    }
    for &(_, _, pl) in &plots {
        let Some(pl) = pl else { continue };
        for i in 0..num_units(g, pl) {
            let rnd = list_damage[g.soren_rand_num(list_damage.len() as i32, "Hasturs Razor") as usize];
            // NULL unit: getDamage() is -1 (never equal) and setDamage is a no-op.
            if let Some(u) = plot_unit(g, pl, i) {
                if rnd != g.units[u].damage {
                    g.unit_set_damage(u, rnd, Some(p));
                }
            }
        }
    }
}

/// `reqHeal(caster)`.
fn req_heal(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let poisoned = g.d.t::<PromotionType>("PROMOTION_POISONED");
    let pl = g.unit_plot(caster);
    // Nothing heals in an invested city; the poison is cured there all the same.
    let invested = g.plot_siege_turns(pl) > 0;
    let mut damaged = false;
    for &u in &g.map.plots[pl].units {
        if g.unit_is_alive(u) && g.units[u].damage > 0 {
            if !invested {
                return None;
            }
            damaged = true;
        }
        if g.units[u].has_promotion[poisoned] {
            return None;
        }
    }
    if damaged {
        return Some(SpellUnmet::NoHealingHere);
    }
    Some(SpellUnmet::Missing(Sought::DamagedOrPromotion(poisoned)))
}

/// `spellHeal(caster, amount)` (XML: `spellHeal(pCaster,20)`).
fn spell_heal(g: &mut Game, caster: UnitId, call: &PyCall) {
    // Without the amount argument Python raises TypeError before doing anything.
    let Some(amount) = call.int_arg(1) else { return };
    let poisoned = g.d.t::<PromotionType>("PROMOTION_POISONED");
    let pl = g.unit_plot(caster);
    for i in 0..num_units(g, pl) {
        // NULL unit: every call is a no-op.
        let Some(u) = plot_unit(g, pl, i) else { continue };
        g.unit_set_has_promotion(u, poisoned, false);
        if g.unit_is_alive(u) {
            // Python: "player doesn't matter - it won't kill" (passes player 0).
            g.unit_change_damage(u, -amount, Some(PlayerId(0)));
        }
    }
}

/// What a Healing Salve cures besides damage.
const SALVE_CURES: [&str; 4] = ["PROMOTION_DISEASED", "PROMOTION_PLAGUED", "PROMOTION_POISONED", "PROMOTION_WITHERED"];

/// `reqHealingSalve(caster)`.
fn req_healing_salve(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let damage = g.units[caster].damage;
    if damage == 0 {
        return Some(SpellUnmet::CasterUndamaged);
    }
    // Nothing heals in an invested city; what else the salve cures is cured there all the same.
    if g.plot_siege_turns(g.unit_plot(caster)) > 0 && !SALVE_CURES.iter().any(|name| g.units[caster].has_promotion[g.d.t::<PromotionType>(name)]) {
        return Some(SpellUnmet::NoHealingHere);
    }
    if !g.players[g.units[caster].owner].human && damage < 25 {
        return Some(SpellUnmet::AiOnly);
    }
    None
}

/// `spellHealingSalve(caster)`.
fn spell_healing_salve(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    g.unit_set_damage(caster, 0, Some(p));
    for name in SALVE_CURES {
        g.unit_set_has_promotion(caster, d.t::<PromotionType>(name), false);
    }
}

/// `reqHellfire(caster)`.
fn req_hellfire(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let p = g.units[caster].owner;
    let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
    if g.player_get_civilization_type(p) != Some(infernal) {
        return Some(SpellUnmet::Civilization(infernal));
    }
    let pl = g.unit_plot(caster);
    if g.map.plots[pl].plot_city.is_some() {
        return Some(SpellUnmet::InCity);
    }
    if g.plot_is_water(pl) {
        return Some(SpellUnmet::OnWater);
    }
    if g.plot_is_sea_ice(pl) {
        return Some(SpellUnmet::SeaIce);
    }
    if let Some(existing) = g.map.plots[pl].improvement_type {
        return Some(SpellUnmet::ImprovementHere(existing));
    }
    let hellfire = d.t::<ImprovementType>("IMPROVEMENT_HELLFIRE");
    // An Oasis, mana or a Crater takes none: the cast was spent for nothing.
    if !g.plot_can_have_improvement(pl, hellfire, None, false) {
        return Some(SpellUnmet::CannotHaveImprovement(hellfire));
    }
    let (x, y) = (g.map.plots[pl].x, g.map.plots[pl].y);
    for (_, _, p2) in square(g, x, y, 2) {
        if p2.is_some_and(|p2| g.map.plots[p2].improvement_type == Some(hellfire)) {
            return Some(SpellUnmet::ImprovementWithin(hellfire, 2));
        }
    }
    if !g.players[p].human && g.plot_is_owned(pl) && g.map.plots[pl].owner == Some(p) {
        return Some(SpellUnmet::AiOnly);
    }
    None
}

/// `reqHeraldsCall(caster)`.
fn req_heralds_call(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let pl = g.unit_plot(caster);
    need(
        g.map.plots[pl].units.iter().any(|&u| g.unit_is_alive(u) && g.units[u].owner == g.units[caster].owner),
        SpellUnmet::Missing(Sought::LivingUnit),
    )
}

/// `spellHeraldsCall(caster)`.
fn spell_heralds_call(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let proms = [
        d.t::<PromotionType>("PROMOTION_VALOR"),
        d.t::<PromotionType>("PROMOTION_BLESSED"),
        d.t::<PromotionType>("PROMOTION_COURAGE"),
        d.t::<PromotionType>("PROMOTION_LOYALTY"),
    ];
    let pl = g.unit_plot(caster);
    for i in 0..num_units(g, pl) {
        // NULL unit: isAlive() is false.
        let Some(u) = plot_unit(g, pl, i) else { continue };
        if g.unit_is_alive(u) && g.units[u].owner == g.units[caster].owner {
            for prom in proms {
                g.unit_set_has_promotion(u, prom, true);
            }
            g.units[u].duration = 1;
        }
    }
}

/// `reqHide(caster)`.
fn req_hide(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    if g.units[caster].made_attack {
        return Some(SpellUnmet::HasAttacked);
    }
    let hidden = g.d.t::<PromotionType>("PROMOTION_HIDDEN");
    if g.units[caster].has_promotion[hidden] {
        return Some(SpellUnmet::CasterHas(hidden));
    }
    None
}

/// `reqHireScorpionClan(caster)`.
fn req_hire_scorpion_clan(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let barbarian_team = g.players[g.barbarian_player()].team;
    need(!caster_at_war(g, caster, barbarian_team), SpellUnmet::AtWarWithBarbarians)
}

/// Body of the `spellHire*` unit spells: one `unit` at the caster.
fn hire_unit(g: &mut Game, caster: UnitId, unit: &str) {
    let p = g.units[caster].owner;
    let (x, y) = xy(g, caster);
    let unit = g.d.t::<UnitType>(unit);
    init_unit(g, p, unit, x, y);
}

/// `spellHireArcher(caster)`.
fn spell_hire_archer(g: &mut Game, caster: UnitId, _call: &PyCall) {
    hire_unit(g, caster, "UNIT_ARCHER_SCORPION_CLAN");
}

/// `spellHireChariot(caster)`.
fn spell_hire_chariot(g: &mut Game, caster: UnitId, _call: &PyCall) {
    hire_unit(g, caster, "UNIT_CHARIOT_SCORPION_CLAN");
}

/// `spellHireGoblin(caster)`.
fn spell_hire_goblin(g: &mut Game, caster: UnitId, _call: &PyCall) {
    hire_unit(g, caster, "UNIT_GOBLIN_SCORPION_CLAN");
}

/// `spellHireUnits(caster)`.
fn spell_hire_units(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    let trigger = g.d.t::<EventTriggerType>("EVENTTRIGGER_MAGNADINE_HIRE_UNITS");
    // NULL city: getID(), getX(), getY() are -1.
    let city = caster_city(g, caster);
    let (x, y) = city.map_or((-1, -1), |c| (g.cities[c].x, g.cities[c].y));
    g.player_init_triggered_data(p, trigger, true, city, x, y, Some(p), None, None, None, None, None);
}

/// `spellHireWolfRider(caster)`.
fn spell_hire_wolf_rider(g: &mut Game, caster: UnitId, _call: &PyCall) {
    hire_unit(g, caster, "UNIT_WOLF_RIDER_SCORPION_CLAN");
}

/// `reqHyboremsWhisper(caster)`.
fn req_hyborems_whisper(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    if g.is_network_multi_player() {
        return Some(SpellUnmet::NetworkGame);
    }
    if g.player_barred_from_cities(g.units[caster].owner) {
        return Some(ONE_CITY);
    }
    let d = g.d;
    need(
        g.cf_get_ashen_veil_city(3).is_some(),
        SpellUnmet::Missing(Sought::ReligionCities(3, d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), d.t::<CivilizationType>("CIVILIZATION_INFERNAL"))),
    )
}

/// `spellHyboremsWhisper(caster)`.
fn spell_hyborems_whisper(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    let trigger = g.d.t::<EventTriggerType>("EVENTTRIGGER_HYBOREMS_WHISPER");
    let (x, y) = xy(g, caster);
    g.player_init_triggered_data(p, trigger, true, None, x, y, Some(p), None, None, None, None, None);
}

/// `reqImpersonateLeader(caster)`.
fn req_impersonate_leader(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    // NULL city: gc.getPlayer(-1) is None, so `.isHuman()` raises: canCast reads that as false.
    let Some(c) = caster_city(g, caster) else { return Some(SpellUnmet::NotInCity) };
    let owner = g.cities[c].owner;
    if owner == g.units[caster].owner {
        return Some(SpellUnmet::InOwnCity);
    }
    // Nobody can take the barbarians' place (`reassign_player_advanced`).
    if !g.is_civ_player_slot(owner) {
        return Some(SpellUnmet::BarbarianCity);
    }
    if g.players[owner].human {
        return Some(SpellUnmet::CityOwnerHuman);
    }
    None
}

/// `spellImpersonateLeader(caster)`.
fn spell_impersonate_leader(g: &mut Game, caster: UnitId, _call: &PyCall) {
    // NULL city: the new player is -1 and reassignPlayerAdvanced does nothing (after the rand).
    let new_player = caster_city(g, caster).map(|c| g.cities[c].owner);
    let old_player = g.units[caster].owner;
    let timer = 5 + g.soren_rand_num(10, "Impersonate Leader");
    if let Some(new_player) = new_player {
        reassign_player_advanced(g, old_player, new_player, timer);
    }
}

/// `reqInquisition(caster)`.
fn req_inquisition(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    // NULL city: Python returns False or raises on gc.getPlayer(-1) (canCast reads false).
    let Some(c) = caster_city(g, caster) else { return Some(SpellUnmet::NotInCity) };
    let state_belief = g.player_get_state_religion(p);
    if state_belief.is_none() && p != g.cities[c].owner {
        return Some(SpellUnmet::NoStateReligionAbroad);
    }
    if state_belief != g.player_get_state_religion(g.cities[c].owner) {
        return Some(SpellUnmet::StateReligionDiffers);
    }
    for target in g.d.religions.keys() {
        if state_belief != Some(target) && g.cities[c].has_religion[target] && !g.city_is_holy_city(c, target) {
            return None;
        }
    }
    Some(SpellUnmet::Missing(Sought::ReligionToRemove))
}

/// `spellInquisition(caster)`.
fn spell_inquisition(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    // NULL city: gc.getPlayer(-1) is None, so Python raises before the rand.
    let Some(c) = caster_city(g, caster) else { return };
    let state_belief = g.player_get_state_religion(g.cities[c].owner);
    let mut rnd = g.soren_rand_num(4, "Bob");
    if state_belief == Some(d.t::<ReligionType>("RELIGION_THE_ORDER")) {
        rnd -= 1;
    }
    for target in d.religions.keys() {
        if state_belief != Some(target) && g.cities[c].has_religion[target] && !g.city_is_holy_city(c, target) {
            g.city_set_has_religion(c, target, false, true, true);
            rnd += 1;
            for b in d.buildings.keys() {
                if d.buildings[b].prereq_religion == Some(target) {
                    g.city_set_num_real_building(c, b, 0);
                }
            }
        }
    }
    if rnd >= 1 {
        g.city_change_hurry_anger_timer(c, rnd);
    }
}

/// `reqIntoTheMist(caster)`. Change from FFH2: its only condition was AI-only (40 units); it is AI
/// timing, in ffh-ai `world_spells` (docs/PORTING.md).
fn req_into_the_mist(_g: &Game, _caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    None
}

/// `spellIntoTheMist(caster)`.
fn spell_into_the_mist(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let hidden = g.d.t::<PromotionType>("PROMOTION_HIDDEN");
    let p = g.units[caster].owner;
    for u in py_unit_list(g, p) {
        if g.units.contains(u) {
            g.unit_set_has_promotion(u, hidden, true);
        }
    }
}

/// `reqIraUnleashed(caster)`.
fn req_ira_unleashed(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    let ira = g.d.t::<UnitClassType>("UNITCLASS_IRA");
    need(g.players[p].unit_class_count[ira] < 4, SpellUnmet::ClassLimit(ira, 4))
}

/// `spellIraUnleashed(caster)`.
fn spell_ira_unleashed(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let count = 4 - g.players[p].unit_class_count[d.t::<UnitClassType>("UNITCLASS_IRA")];
    let ira = d.t::<UnitType>("UNIT_IRA");
    let (x, y) = xy(g, caster);
    for _ in 0..count {
        init_unit(g, p, ira, x, y);
    }
}

/// The great-person specialists `reqKidnap` / `spellKidnap` look at, in Python order, with the
/// unit `spellKidnap` creates for each.
pub const KIDNAP_TARGETS: [(&str, &str); 5] = [
    ("SPECIALIST_GREAT_PRIEST", "UNIT_PROPHET"),
    ("SPECIALIST_GREAT_ARTIST", "UNIT_ARTIST"),
    ("SPECIALIST_GREAT_MERCHANT", "UNIT_MERCHANT"),
    ("SPECIALIST_GREAT_ENGINEER", "UNIT_ENGINEER"),
    ("SPECIALIST_GREAT_SCIENTIST", "UNIT_SCIENTIST"),
];

/// `pCity.getFreeSpecialistCount(eSpecialist)`; the NULL city answers -1.
fn free_specialist_count(g: &Game, city: Option<CityId>, specialist: SpecialistType) -> i32 {
    city.map_or(-1, |c| g.cities[c].free_specialist_count[specialist])
}

/// `reqKidnap(caster)`.
fn req_kidnap(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let city = caster_city(g, caster);
    // NULL city: getTeam() is NO_TEAM and every count is -1 (so the sum is not 0).
    if let Some(c) = city {
        if g.city_team(c) == g.unit_get_team(caster) {
            return Some(SpellUnmet::InTeamCity);
        }
    }
    let mut i = 0;
    for (specialist, _) in KIDNAP_TARGETS {
        i += free_specialist_count(g, city, g.d.t::<SpecialistType>(specialist));
    }
    need(i != 0, SpellUnmet::Missing(Sought::SettledGreatPerson))
}

/// `spellKidnap(caster)`.
fn spell_kidnap(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let city = caster_city(g, caster);
    // iUnit/iSpec: the last specialist present wins; unbound (None) when there is none.
    let mut target = None;
    for (specialist, unit) in KIDNAP_TARGETS {
        let specialist = d.t::<SpecialistType>(specialist);
        if free_specialist_count(g, city, specialist) > 0 {
            target = Some((d.t::<UnitType>(unit), specialist));
        }
    }
    // FfH: 8 x strength; 8 x its attack rating / 10 (docs/PORTING.md).
    let mut chance = g.unit_attack_rating(caster) * 8 / 10;
    if chance > 95 {
        chance = 95;
    }
    let p = g.units[caster].owner;
    if g.soren_rand_num(100, "Kidnap") <= chance {
        // Unbound iUnit: Python raises NameError here.
        let Some((unit, specialist)) = target else { return };
        let (x, y) = xy(g, caster);
        init_unit(g, p, unit, x, y);
        if let Some(c) = city {
            g.city_change_free_specialist_count(c, specialist, -1);
        }
    } else {
        if g.soren_rand_num(100, "Kidnap") <= 50 {
            // NULL capital: the Python moves the caster to (-1, -1), off the map unless it
            // wraps; here it stays where it is.
            if let Some(c) = g.player_get_capital_city(p) {
                let (cx, cy) = (g.cities[c].x, g.cities[c].y);
                g.unit_set_xy(caster, cx, cy, false);
            }
        } else {
            // Python passes player 0 as the killer.
            g.unit_kill(caster, true, Some(PlayerId(0)));
        }
        // NULL city: startWar(.., -1, ..) raises on gc.getPlayer(-1).
        if let Some(c) = city {
            let city_owner = g.cities[c].owner;
            g.cf_start_war(p, city_owner, WarPlanType::WARPLAN_TOTAL);
        }
    }
}

/// `reqLegends(caster)`. Change from FFH2: its AI-only branch (5 cities) is AI timing, in ffh-ai
/// `world_spells` (docs/PORTING.md).
fn req_legends(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let player = &g.players[g.units[caster].owner];
    if player.num_cities() == 0 {
        return Some(SpellUnmet::NoCities);
    }
    None
}

/// `spellLegends(caster)`.
fn spell_legends(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let p = g.units[caster].owner;
    for c in py_city_list(g, p) {
        g.city_change_culture(c, p, 300, true, true);
    }
}

/// `reqLichdom(caster)`.
fn req_lichdom(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let d = g.d;
    let unit_class = g.unit_get_unit_class_type(caster);
    let flesh_golem = d.t::<UnitClassType>("UNITCLASS_FLESH_GOLEM");
    if unit_class == flesh_golem {
        return Some(SpellUnmet::UnitClass(flesh_golem));
    }
    let puppet = d.t::<PromotionType>("PROMOTION_PUPPET");
    if g.units[caster].has_promotion[puppet] {
        return Some(SpellUnmet::CasterHas(puppet));
    }
    if is_world_unit_class(d, unit_class) {
        return Some(SpellUnmet::WorldUnit);
    }
    let p = g.units[caster].owner;
    let lich = d.t::<UnitClassType>("UNITCLASS_LICH");
    if g.players[p].unit_class_count[lich] >= 4 {
        return Some(SpellUnmet::ClassLimit(lich, 4));
    }
    None
}

/// `reqMask(caster)`.
fn req_mask(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    if g.unit_is_hidden_nationality(caster) {
        return Some(SpellUnmet::HiddenNationality);
    }
    if g.unit_has_cargo(caster) {
        return Some(SpellUnmet::HasCargo);
    }
    if g.unit_is_cargo(caster) {
        return Some(SpellUnmet::IsCargo);
    }
    // pGroup.isNone(): no selection group.
    if let Some(group) = g.units[caster].group.and_then(|grp| g.groups.get(grp)) {
        if group.units.len() > 1 {
            return Some(SpellUnmet::InGroup);
        }
    }
    None
}

/// `reqMezmerizeAnimal(caster)`.
fn req_mezmerize_animal(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let animal = g.d.t::<UnitCombatType>("UNITCOMBAT_ANIMAL");
    let (x, y) = xy(g, caster);
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        for &u in &g.map.plots[pl].units {
            if g.unit_get_unit_combat_type(u) == Some(animal) && caster_at_war(g, caster, g.unit_get_team(u)) {
                return None;
            }
        }
    }
    Some(SpellUnmet::Missing(Sought::EnemyOfCombat(animal, 1)))
}

/// `spellMezmerizeAnimal(caster)`.
fn spell_mezmerize_animal(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let animal = g.d.t::<UnitCombatType>("UNITCOMBAT_ANIMAL");
    let spell = g.d.t::<SpellType>("SPELL_MEZMERIZE_ANIMAL");
    let p = g.units[caster].owner;
    let (x, y) = xy(g, caster);
    let mut converted = Vec::new();
    for (_, _, pl) in square(g, x, y, 1) {
        let Some(pl) = pl else { continue };
        for i in 0..num_units(g, pl) {
            // NULL unit: getUnitCombatType() is -1.
            let Some(u) = plot_unit(g, pl, i) else { continue };
            if g.unit_get_unit_combat_type(u) == Some(animal)
                && caster_at_war(g, caster, g.unit_get_team(u))
                && !g.units[u].death_delay
                && !g.unit_is_resisted(u, caster, spell)
            {
                let unit_type = g.units[u].unit_type;
                let (cx, cy) = xy(g, caster);
                let new_unit = init_unit(g, p, unit_type, cx, cy);
                g.unit_convert(new_unit, u);
                converted.push((new_unit, u));
            }
        }
    }
    for (new_unit, old) in converted {
        converted_to_its_domain(g, new_unit, old);
    }
}

/// `reqMirror(caster)`.
fn req_mirror(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let p = g.units[caster].owner;
    let pl = g.unit_plot(caster);
    if g.unit_is_immune_to_magic(caster) {
        return Some(SpellUnmet::ImmuneToMagic);
    }
    if g.plot_is_visible_enemy_unit(pl, p) {
        return Some(SpellUnmet::VisibleEnemyOnPlot);
    }
    None
}

/// `spellMirror(caster)`.
fn spell_mirror(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let p = g.units[caster].owner;
    let unit_type = g.units[caster].unit_type;
    let (x, y) = xy(g, caster);
    let new_unit = init_unit(g, p, unit_type, x, y);
    g.unit_uncount_created(unit_type);
    g.inherit_mutation(new_unit, caster);
    for prom in d.promotions.keys() {
        let has = g.units[caster].has_promotion[prom];
        if prom.i() == d.defines.mutated_promotion {
            // The mark alone, as `unit_convert` copies it: the setter would roll new mutations.
            g.units[new_unit].has_promotion[prom] = has;
            continue;
        }
        g.unit_set_has_promotion(new_unit, prom, has);
        if d.promotions[prom].equipment {
            g.unit_set_has_promotion(new_unit, prom, false);
        }
    }
    g.unit_set_has_promotion(new_unit, d.t::<PromotionType>("PROMOTION_ILLUSION"), true);
    g.unit_set_has_promotion(new_unit, d.t::<PromotionType>("PROMOTION_IMMORTAL"), false);
    if g.unit_is_immortal(new_unit) {
        g.unit_change_immortal(new_unit, -1);
    }
    let damage = g.units[caster].damage;
    g.unit_set_damage(new_unit, damage, Some(p));
    let level = g.units[caster].level;
    g.unit_set_level(new_unit, level);
    let experience = g.units[caster].experience;
    g.unit_set_experience(new_unit, experience, -1);
    g.units[new_unit].has_casted = true;
    g.units[new_unit].duration = 1;
}

impl Game {
    /// The teams at war with `team` that a Peace spell makes peace with, in id order: not the
    /// barbarians, nor the Host of a crusade, which makes none (docs/CRUSADE.md, "The Host"), nor a
    /// team a game option keeps at war with it ([`Game::options_bar_peace`]).
    pub fn team_wars_peace_ends(&self, team: TeamId) -> Vec<TeamId> {
        self.wars_with_civilizations(team).filter(|&t| self.options_bar_peace(team, t).is_none()).collect()
    }

    /// The living teams at war with `team`, in id order, but for the barbarians and crusades' Hosts.
    fn wars_with_civilizations(&self, team: TeamId) -> impl Iterator<Item = TeamId> + '_ {
        self.civ_team_ids().filter(move |&t| self.teams[team].at_war[t] && self.team_is_alive(t) && !self.team_is_crusade_host(t))
    }
}

/// Shared by both Peace spells: a war they can end, in a game whose wars can end.
fn req_war_to_end(g: &Game, caster: UnitId) -> Option<SpellUnmet> {
    if g.is_option(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE) {
        return Some(SpellUnmet::GameOption(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE));
    }
    let team = g.unit_get_team(caster);
    if !g.team_wars_peace_ends(team).is_empty() {
        return None;
    }
    // Wars, but only such as Always War would declare again.
    let held = g.wars_with_civilizations(team).find_map(|t| g.options_bar_peace(team, t));
    Some(held.map_or(SpellUnmet::NotAtWar, SpellUnmet::GameOption))
}

/// `reqPeace(caster)`.
fn req_peace(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    req_war_to_end(g, caster)
}

/// Body shared by `spellPeace` / `spellPeaceSevenPines`: peace in every war it can end
/// (`team_wars_peace_ends`), then the Armageddon counter is halved.
fn make_peace_with_all(g: &mut Game, caster: UnitId) {
    let team = g.unit_get_team(caster);
    for enemy in g.team_wars_peace_ends(team) {
        g.team_make_peace(team, enemy, true);
    }
    // Half of the raw counter (FFH2 took half of its percentage off the raw points). The Last Days
    // option doubles every change, so there half as much is asked for.
    let mut change = g.global_counter / 2;
    if g.is_option(GameOptionType::GAMEOPTION_DOUBLE_GLOBAL_COUNTER) {
        change /= 2;
    }
    g.change_global_counter(-change);
}

/// `spellPeace(caster)`.
fn spell_peace(g: &mut Game, caster: UnitId, _call: &PyCall) {
    make_peace_with_all(g, caster);
}

/// `reqPeaceSevenPines(caster)`.
fn req_peace_seven_pines(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    let pl = g.unit_plot(caster);
    if !g.map.plots[pl].python_active {
        return Some(SpellUnmet::PlotSpent);
    }
    req_war_to_end(g, caster)
}

/// `spellPeaceSevenPines(caster)`.
fn spell_peace_seven_pines(g: &mut Game, caster: UnitId, _call: &PyCall) {
    make_peace_with_all(g, caster);
    let pl = g.unit_plot(caster);
    g.map.plots[pl].python_active = false;
}

/// `reqPillarofFire(caster)`.
fn req_pillar_of_fire(g: &Game, caster: UnitId, _call: &PyCall) -> Option<SpellUnmet> {
    req_enemy_only_plot_within_2(g, caster)
}

/// `spellPillarofFire(caster)`.
fn spell_pillar_of_fire(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let d = g.d;
    let fire = d.t::<DamageType>("DAMAGE_FIRE");
    let best_plot = pillar_of_fire_target(g, caster);
    let Some(best) = best_plot else { return };
    g.plot_do_damage(best, 50, 75, Some(caster), Some(fire), true);
    // The target's own forest or jungle may catch fire. (The Python tested `pPlot`, the last plot
    // scanned, (x + 2, y + 2): docs/PORTING.md, "Changes from FFH2".)
    let feature = g.map.plots[best].feature_type;
    if feature == Some(d.t::<FeatureType>("FEATURE_FOREST")) || feature == Some(d.t::<FeatureType>("FEATURE_JUNGLE")) {
        let valid = g.map.plots[best].improvement_type.map_or(true, |imp| !d.improvements[imp].permanent);
        if valid && g.soren_rand_num(100, "Flames Spread") <= d.defines.flames_spread_chance {
            g.plot_set_improvement_type(best, Some(d.t::<ImprovementType>("IMPROVEMENT_SMOKE")));
        }
    }
    // CyEngine().triggerEffect(EFFECT_PILLAR_OF_FIRE) is graphics only.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{GameSetup, SlotStatus};

    /// Every callback name this module registers is used by the XML in the matching slot.
    #[test]
    fn registered_names_resolve() {
        for name in ["spellHeal", "spellPillarofFire", "spellAddToFleshGolem"] {
            assert!(find_spell(name).is_some(), "{name}");
        }
        for name in ["reqPillarofFire", "reqAddToFreakShowHuman", "reqHyboremsWhisper"] {
            assert!(find_req(name).is_some(), "{name}");
        }
        assert!(find_combat_fn("postCombatWolfRider").is_some());
        assert!(find_spell("reqPirateCove").is_none() && find_req("reqPirateCove").is_none());
        assert!(find_plot_fn("spellHeal").is_none() && find_vote_fn("spellHeal").is_none());
    }

    /// A started duel-size game, players 0 and 1, and a land plot without units.
    fn started_game() -> (Game, PlotIdx) {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        g.game_init();
        let at = g
            .map
            .plot_ids()
            .find(|&p| !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].units.is_empty() && g.map.plots[p].owner.is_none())
            .expect("an empty land plot");
        (g, at)
    }

    /// A Water Elemental that dies in battle splits in two; one a battle called for its caster is
    /// the battle's only and leaves nothing on the map.
    #[test]
    fn a_bound_water_elemental_does_not_split() {
        for (bound, left) in [(true, 1), (false, 3)] {
            let (mut g, at) = started_game();
            let ty = g.d.t::<UnitType>("UNIT_WATER_ELEMENTAL");
            let (x, y) = g.map.xy(at);
            let fallen = init_unit(&mut g, PlayerId(0), ty, x, y);
            let killer = g.players[PlayerId(1)].units[0];
            g.units[fallen].duration = 2;
            g.units[fallen].battle_summon = bound;
            g.py_post_combat_lost(fallen, killer);
            // (The fallen one itself is still there: its battle kills it later.)
            assert_eq!(g.units.iter().filter(|(_, u)| u.unit_type == ty).count(), left, "bound: {bound}");
        }
    }

    /// The Undercouncil's Slave Trade lets a member sell a Slave: a spell whose only effect is the
    /// gold it pays can be cast.
    #[test]
    fn a_slave_is_sold_under_the_slave_trade() {
        let (mut g, at) = started_game();
        let d = g.d;
        let p = PlayerId(0);
        let (x, y) = g.map.xy(at);
        // (A council's member has votes: some population.)
        g.player_init_city(p, x, y, true, true);
        let slave = init_unit(&mut g, p, d.t::<UnitType>("UNIT_SLAVE"), x, y);
        let sell = d.t::<SpellType>("SPELL_SLAVE_TRADE_SELL");
        assert!(!g.unit_can_cast(slave, sell, false), "no Slave Trade");
        for v in d.vote_sources.keys() {
            if let Some(c) = d.vote_sources[v].civic {
                if let Some(o) = d.civics[c].civic_option_type {
                    g.player_set_civics(p, o, Some(c));
                }
            }
            g.players[p].loyal_member[v] = true;
            g.slave_trade[v] = true;
            if g.player_is_slave_trade(p) {
                break;
            }
        }
        assert!(g.player_is_slave_trade(p), "a member of a council with the Slave Trade");
        assert_eq!(g.unit_cast_refusal(slave, sell, false), None);
        let gold = g.players[p].gold;
        g.unit_cast(slave, sell);
        assert_eq!(g.players[p].gold, gold + 10);
        assert!(!g.units.contains(slave) || g.units[slave].death_delay, "the slave is sold");
    }

    /// The callback `name(pCaster)`.
    fn call(name: &str) -> PyCall {
        PyCall::parse(&format!("{name}(pCaster)")).expect("a call")
    }

    /// A sea animal taken by a caster on the shore is his on the water, not on his land tile.
    #[test]
    fn a_sea_animal_taken_from_the_shore_stays_at_sea() {
        for mesmerized in [true, false] {
            let (mut g, _) = started_game();
            let d = g.d;
            let (us, barbarian) = (PlayerId(0), g.barbarian_player());
            // (Domination passes over units an AI's caster rarely takes.)
            g.players[us].human = true;
            // (Whatever civilization he drew: the Clan is at peace with them.)
            let (ours, theirs) = (g.players[us].team, g.players[barbarian].team);
            g.teams[ours].at_war[theirs] = true;
            g.teams[theirs].at_war[ours] = true;
            let (shore, sea) = g
                .map
                .plot_ids()
                .find_map(|p| {
                    if g.plot_is_water(p) || g.plot_is_peak(p) || g.map.plots[p].owner.is_some() {
                        return None;
                    }
                    let (x, y) = g.map.xy(p);
                    let around: Vec<PlotIdx> = square(&g, x, y, 1).into_iter().filter_map(|(_, _, q)| q).collect();
                    if around.iter().any(|&q| !g.map.plots[q].units.is_empty()) {
                        return None;
                    }
                    around.into_iter().find(|&q| g.plot_is_water(q) && !g.plot_is_sea_ice(q)).map(|q| (p, q))
                })
                .expect("a shore");
            let ((x, y), (sx, sy)) = (g.map.xy(shore), g.map.xy(sea));
            let caster = init_unit(&mut g, us, d.t::<UnitType>(if mesmerized { "UNIT_SATYR" } else { "UNIT_ARCHMAGE" }), x, y);
            let serpent = d.t::<UnitType>("UNIT_SEA_SERPENT");
            init_unit(&mut g, barbarian, serpent, sx, sy);
            // (It can resist.)
            let mut taken = None;
            for _ in 0..200 {
                if mesmerized {
                    spell_mezmerize_animal(&mut g, caster, &call("spellMezmerizeAnimal"));
                } else {
                    spell_domination(&mut g, caster, &call("spellDomination"));
                }
                taken = g.players[us].units.iter().copied().find(|&u| g.units[u].unit_type == serpent);
                if taken.is_some() {
                    break;
                }
            }
            let taken = taken.expect("200 casts and no serpent");
            assert!(g.plot_is_water(g.unit_plot(taken)), "mesmerized: {mesmerized}");
        }
    }

    /// A land unit taken from the shore by a caster aboard a ship is aboard too, or in boats when
    /// the ship is full (the entity audit, F1806).
    #[test]
    fn a_land_unit_taken_from_a_ship_stays_at_sea() {
        for (mesmerized, prey, fillers) in [(true, "UNIT_WOLF", 0), (false, "UNIT_AXEMAN", 0), (false, "UNIT_AXEMAN", 2)] {
            let (mut g, _) = started_game();
            let d = g.d;
            let (us, barbarian) = (PlayerId(0), g.barbarian_player());
            // (Domination passes over units an AI's caster rarely takes.)
            g.players[us].human = true;
            let (ours, theirs) = (g.players[us].team, g.players[barbarian].team);
            g.teams[ours].at_war[theirs] = true;
            g.teams[theirs].at_war[ours] = true;
            let (sea, shore) = g
                .map
                .plot_ids()
                .find_map(|p| {
                    if !g.plot_is_water(p) || g.plot_is_sea_ice(p) {
                        return None;
                    }
                    let (x, y) = g.map.xy(p);
                    let around: Vec<PlotIdx> = square(&g, x, y, 1).into_iter().filter_map(|(_, _, q)| q).collect();
                    if around.iter().any(|&q| !g.map.plots[q].units.is_empty()) {
                        return None;
                    }
                    around.into_iter().find(|&q| !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].owner.is_none()).map(|q| (p, q))
                })
                .expect("a coast");
            let ((x, y), (sx, sy)) = (g.map.xy(sea), g.map.xy(shore));
            init_unit(&mut g, us, d.t::<UnitType>("UNIT_GALLEON"), x, y);
            let caster = init_unit(&mut g, us, d.t::<UnitType>(if mesmerized { "UNIT_SATYR" } else { "UNIT_ARCHMAGE" }), x, y);
            assert!(g.unit_is_cargo(caster));
            for _ in 0..fillers {
                init_unit(&mut g, us, d.t::<UnitType>("UNIT_WARRIOR"), x, y);
            }
            let prey = d.t::<UnitType>(prey);
            init_unit(&mut g, barbarian, prey, sx, sy);
            // (It can resist.)
            let mut taken = None;
            for _ in 0..200 {
                if mesmerized {
                    spell_mezmerize_animal(&mut g, caster, &call("spellMezmerizeAnimal"));
                } else {
                    spell_domination(&mut g, caster, &call("spellDomination"));
                }
                taken = g.players[us].units.iter().copied().find(|&u| g.units[u].unit_type == prey);
                if taken.is_some() {
                    break;
                }
            }
            let taken = taken.expect("200 casts and nothing taken");
            assert_eq!(g.unit_plot(taken), sea, "mesmerized: {mesmerized}, {fillers} more aboard");
            // A Galleon carries three.
            assert_eq!(g.unit_is_cargo(taken), fillers == 0);
            assert_eq!(g.unit_is_in_boats(taken), fillers == 2);
        }
    }

    /// A Font of Rebirth's mark is the saved unit's own: neither a Mimic nor a Flesh Golem takes it.
    #[test]
    fn reborn_is_not_copied() {
        let (mut g, at) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        let (x, y) = g.map.xy(at);
        let reborn = d.t::<PromotionType>("PROMOTION_REBORN");
        let saved = init_unit(&mut g, us, d.t::<UnitType>("UNIT_WARRIOR"), x, y);
        g.unit_set_has_promotion(saved, reborn, true);
        let golem = init_unit(&mut g, us, d.t::<UnitType>("UNIT_FLESH_GOLEM"), x, y);
        spell_add_to_flesh_golem(&mut g, saved, &call("spellAddToFleshGolem"));
        assert!(!g.units[golem].has_promotion[reborn], "Flesh Golem");
        // One promotion a battle: more battles than there are to gain.
        let mimic = init_unit(&mut g, PlayerId(1), d.t::<UnitType>("UNIT_MIMIC"), x, y);
        for _ in 0..d.promotions.len() {
            post_combat_mimic(&mut g, mimic, saved, &call("postCombatMimic"));
        }
        assert!(!g.units[mimic].has_promotion[reborn], "Mimic");
    }

    /// Call Blizzard's tundra stays when a temporary terrain on the tile would have run out.
    #[test]
    fn call_blizzard_s_tundra_is_for_good() {
        let (mut g, at) = started_game();
        let d = g.d;
        let (x, y) = g.map.xy(at);
        let beside = square(&g, x, y, 1).into_iter().filter_map(|(_, _, q)| q).find(|&q| q != at).expect("a neighbour");
        g.plot_set_terrain_type(at, d.t::<TerrainType>("TERRAIN_DESERT"), false);
        g.plot_set_temp_terrain_type(at, d.t::<TerrainType>("TERRAIN_PLAINS"), 5);
        assert!(g.map.plots[at].real_terrain_type.is_some() && g.map.plots[at].temp_terrain_timer > 0);
        g.plot_set_feature_type(beside, Some(d.t::<FeatureType>("FEATURE_BLIZZARD")));
        let priest = init_unit(&mut g, PlayerId(0), d.t::<UnitType>("UNIT_PRIEST_OF_WINTER"), x, y);
        spell_call_blizzard(&mut g, priest, &call("spellCallBlizzard"));
        assert_eq!(g.map.plots[at].terrain_type, Some(d.t::<TerrainType>("TERRAIN_TUNDRA")));
        assert_eq!((g.map.plots[at].real_terrain_type, g.map.plots[at].temp_terrain_timer), (None, 0));
    }

    /// Neither an Earthquake nor a city fire takes a stronghold's Wonder building, which nobody
    /// could build again; other buildings fall.
    #[test]
    fn a_wonder_building_survives_earthquake_and_fire() {
        for quake in [true, false] {
            let (mut g, at) = started_game();
            let d = g.d;
            let us = PlayerId(0);
            let (x, y) = g.map.xy(at);
            let city = g.player_init_city(us, x, y, true, true);
            let card = d.t::<TechType>("TECH_CARD_LIVING_WALLS");
            let (wonder, walls) = (d.t::<BuildingType>("BUILDING_LIVING_WALLS"), d.t::<BuildingType>("BUILDING_WALLS"));
            assert_eq!(crate::deck::wonder_building(d, card), Some(wonder));
            g.cities[city].wonder = Some(card);
            for b in [wonder, walls] {
                g.city_set_num_real_building(city, b, 1);
            }
            let caster = init_unit(&mut g, us, d.t::<UnitType>("UNIT_WARRIOR"), x, y);
            for _ in 0..100 {
                if quake {
                    spell_earthquake(&mut g, caster, &call("spellEarthquake"));
                } else {
                    g.cf_do_city_fire(city);
                }
            }
            assert_eq!(g.cities[city].num_real_building[walls], 0, "quake: {quake}");
            assert_eq!(g.cities[city].num_real_building[wonder], 1, "quake: {quake}");
        }
    }

    /// An Earthquake leaves the Demonic Citizens that mark an Infernal city: nothing restores them
    /// (the entity audit, F1456).
    #[test]
    fn an_earthquake_spares_the_demonic_citizens() {
        let (mut g, at) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        let (x, y) = g.map.xy(at);
        let city = g.player_init_city(us, x, y, true, true);
        let (demons, walls) = (d.t::<BuildingType>("BUILDING_DEMONIC_CITIZENS"), d.t::<BuildingType>("BUILDING_WALLS"));
        for b in [demons, walls] {
            g.city_set_num_real_building(city, b, 1);
        }
        let caster = init_unit(&mut g, us, d.t::<UnitType>("UNIT_WARRIOR"), x, y);
        for _ in 0..100 {
            spell_earthquake(&mut g, caster, &call("spellEarthquake"));
        }
        assert_eq!(g.cities[city].num_real_building[walls], 0);
        assert_eq!(g.cities[city].num_real_building[demons], 1);
    }

    /// Hellfire needs a tile that can hold one: not an Oasis.
    #[test]
    fn hellfire_needs_a_place_for_it() {
        let (mut g, at) = started_game();
        let d = g.d;
        g.setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL"));
        g.plot_set_bonus_type(at, None);
        g.plot_set_improvement_type(at, None);
        g.plot_set_feature_type(at, None);
        g.plot_set_terrain_type(at, d.t::<TerrainType>("TERRAIN_DESERT"), false);
        let (x, y) = g.map.xy(at);
        let priest = init_unit(&mut g, PlayerId(0), d.t::<UnitType>("UNIT_WARRIOR"), x, y);
        assert_eq!(req_hellfire(&g, priest, &call("reqHellfire")), None);
        g.plot_set_feature_type(at, Some(d.t::<FeatureType>("FEATURE_OASIS")));
        let hellfire = d.t::<ImprovementType>("IMPROVEMENT_HELLFIRE");
        assert_eq!(req_hellfire(&g, priest, &call("reqHellfire")), Some(SpellUnmet::CannotHaveImprovement(hellfire)));
    }

    /// A second Feed before the first one's Bloodpet is gone takes the other Bloodpet.
    #[test]
    fn two_feeds_take_two_bloodpets() {
        let (mut g, at) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        let (x, y) = g.map.xy(at);
        let (vampire, bloodpet) = (d.t::<UnitType>("UNIT_VAMPIRE"), d.t::<UnitType>("UNIT_BLOODPET"));
        let pets = [init_unit(&mut g, us, bloodpet, x, y), init_unit(&mut g, us, bloodpet, x, y)];
        for _ in 0..2 {
            let v = init_unit(&mut g, us, vampire, x, y);
            g.unit_set_damage(v, 40, None);
            spell_feed(&mut g, v, &call("spellFeed"));
            assert_eq!(g.units[v].damage, 20);
        }
        assert!(pets.iter().all(|&p| !g.units.contains(p) || g.units[p].death_delay));
    }

    /// A Bloodpet fed on is used up, also an immortal one: it is not reborn in the capital (the entity
    /// audit, F1909).
    #[test]
    fn an_immortal_bloodpet_fed_on_is_gone() {
        let (mut g, at) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        let (x, y) = g.map.xy(at);
        let pet = init_unit(&mut g, us, d.t::<UnitType>("UNIT_BLOODPET"), x, y);
        g.unit_set_has_promotion(pet, d.t::<PromotionType>("PROMOTION_IMMORTAL"), true);
        assert!(g.unit_is_immortal(pet));
        let vampire = init_unit(&mut g, us, d.t::<UnitType>("UNIT_VAMPIRE"), x, y);
        g.unit_set_damage(vampire, 40, None);
        spell_feed(&mut g, vampire, &call("spellFeed"));
        assert!(!g.units.contains(pet) || (g.units[pet].death_delay && !g.unit_is_immortal(pet)), "a final death");
    }

    /// Under One City Challenge a human with a city takes no other: Rantine's Convert City refuses,
    /// and so do Basium's and Hyborem's Whisper, whose ritual cannot be built. An AI takes one, and so does a human without the
    /// option (the entity audit, F1906).
    #[test]
    fn one_city_challenge_bars_a_human_from_converted_cities() {
        let (mut g, _) = started_game();
        let d = g.d;
        let (us, barbarian) = (PlayerId(0), g.barbarian_player());
        let found = |g: &mut Game, p: PlayerId| -> CityId {
            let at = g
                .map
                .plot_ids()
                .find(|&q| {
                    let (x, y) = g.map.xy(q);
                    !g.plot_is_water(q) && !g.plot_is_peak(q) && g.map.plots[q].units.is_empty() && g.player_can_found(p, x, y, false)
                })
                .expect("a plot for a city");
            let (x, y) = g.map.xy(at);
            g.player_init_city(p, x, y, true, true)
        };
        let taken = found(&mut g, barbarian);
        let (x, y) = (g.cities[taken].x, g.cities[taken].y);
        // At peace with the barbarians, as the Clan is.
        let (ours, theirs) = (g.players[us].team, g.players[barbarian].team);
        g.teams[ours].at_war[theirs] = false;
        g.teams[theirs].at_war[ours] = false;
        let rantine = init_unit(&mut g, us, d.t::<UnitType>("UNIT_RANTINE"), x, y);
        let one_city = SpellUnmet::GameOption(GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE);
        let refusals = |g: &Game| {
            [
                req_convert_city_rantine(g, rantine, &call("reqConvertCityRantine")),
                req_convert_city_basium(g, rantine, &call("reqConvertCityBasium")),
                req_hyborems_whisper(g, rantine, &call("reqHyboremsWhisper")),
            ]
        };
        g.setup.options[GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE] = true;
        g.players[us].human = true;
        // Without a city, the first is theirs to take.
        let none = refusals(&g);
        assert!(none.iter().all(|r| r.as_ref() != Some(&one_city)), "{none:?}");
        let home = found(&mut g, us);
        let ritual = d.t::<ProjectType>("PROJECT_RITUAL_HYBOREMS_WHISPER");
        let no_ritual = Some(crate::city::refusal::PyCreateRefusal::GameOption(GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE));
        assert_eq!(g.py_create_refusal(home, ritual, false, false), no_ritual);
        let barred = refusals(&g);
        assert!(barred.iter().all(|r| r.as_ref() == Some(&one_city)), "{barred:?}");
        g.players[us].human = false;
        assert_ne!(g.py_create_refusal(home, ritual, false, false), no_ritual);
        let ai = refusals(&g);
        assert!(ai.iter().all(|r| r.as_ref() != Some(&one_city)), "{ai:?}");
        g.players[us].human = true;
        g.setup.options[GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE] = false;
        let open = refusals(&g);
        assert!(open.iter().all(|r| r.as_ref() != Some(&one_city)), "{open:?}");
    }

    /// A Goblin that beats two wolves is one Wolf Rider: the converted Goblin, still there until
    /// its delayed death, is not converted again.
    #[test]
    fn a_goblin_that_beats_two_wolves_is_one_wolf_rider() {
        let (mut g, at) = started_game();
        let d = g.d;
        let (us, barbarian) = (PlayerId(0), g.barbarian_player());
        let (x, y) = g.map.xy(at);
        let goblin = init_unit(&mut g, us, d.t::<UnitType>("UNIT_GOBLIN"), x, y);
        let den = g
            .map
            .plot_ids()
            .find(|&p| p != at && !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].units.is_empty() && g.map.plots[p].owner.is_none())
            .expect("another empty land plot");
        let (wx, wy) = g.map.xy(den);
        let wolf = d.t::<UnitType>("UNIT_WOLF");
        let first = init_unit(&mut g, barbarian, wolf, wx, wy);
        let second = init_unit(&mut g, barbarian, wolf, wx, wy);
        g.py_post_combat_won(goblin, first);
        g.py_post_combat_won(goblin, second);
        let rider = d.t::<UnitType>("UNIT_WOLF_RIDER");
        assert_eq!(g.players[us].units.iter().filter(|&&u| g.units[u].unit_type == rider).count(), 1);
    }

    /// A ship full with a Skeleton Crew's extra space keeps that crew until it has room: one free
    /// space for a normal crew or Buccaneers, two for Longshoremen.
    #[test]
    fn a_loaded_ship_keeps_its_skeleton_crew() {
        let (mut g, _) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        g.players[us].human = true;
        let sea = g.map.plot_ids().find(|&p| g.plot_is_water(p) && g.map.plots[p].units.is_empty()).expect("water");
        let (x, y) = g.map.xy(sea);
        let ship = init_unit(&mut g, us, d.t::<UnitType>("UNIT_GALLEON"), x, y);
        g.unit_set_has_promotion(ship, d.t::<PromotionType>("PROMOTION_SKELETON_CREW"), true);
        let space = g.units[ship].cargo_capacity;
        assert!(space >= 3);
        for (free, normal, longshoremen) in [(0, false, false), (1, true, false), (2, true, true)] {
            g.units[ship].cargo = space - free;
            let want = |ok: bool| if ok { None } else { Some(SpellUnmet::NoCargoSpace) };
            assert_eq!(req_crew_normal_crew(&g, ship, &call("reqCrewNormalCrew")), want(normal), "{free} free");
            assert_eq!(req_crew_buccaneers(&g, ship, &call("reqCrewBuccaneers")), want(normal), "{free} free");
            assert_eq!(req_crew_longshoremen(&g, ship, &call("reqCrewLongshoremen")), want(longshoremen), "{free} free");
        }
        g.units[ship].cargo = 0;
    }

    /// A Galley has no cargo space to give Longshoremen, also not by way of a Skeleton Crew, whose
    /// space goes with it (the entity audit, F1763).
    #[test]
    fn a_galley_takes_no_longshoremen() {
        let (mut g, _) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        g.players[us].human = true;
        let sea = g.map.plot_ids().find(|&p| g.plot_is_water(p) && g.map.plots[p].units.is_empty()).expect("water");
        let (x, y) = g.map.xy(sea);
        let galley = init_unit(&mut g, us, d.t::<UnitType>("UNIT_GALLEY"), x, y);
        assert_eq!(g.units[galley].cargo_capacity, 0);
        assert_eq!(req_crew_longshoremen(&g, galley, &call("reqCrewLongshoremen")), Some(SpellUnmet::NoCargoSpace));
        g.unit_set_has_promotion(galley, d.t::<PromotionType>("PROMOTION_SKELETON_CREW"), true);
        assert_eq!(g.units[galley].cargo_capacity, 1);
        assert_eq!(req_crew_longshoremen(&g, galley, &call("reqCrewLongshoremen")), Some(SpellUnmet::NoCargoSpace));
        assert_eq!(req_crew_normal_crew(&g, galley, &call("reqCrewNormalCrew")), None);
        assert_eq!(req_crew_buccaneers(&g, galley, &call("reqCrewBuccaneers")), None);
    }

    /// The copy of a mutated unit's promotions rolls no mutations of its own: a puppet is not
    /// Mutated, and a Flesh Golem fed a mutated unit takes only what that unit has (the entity
    /// audit, F1764); nor does the Black Mirror's illusion (F1844).
    #[test]
    fn a_copy_is_not_mutated_anew() {
        let (mut g, at) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        let (x, y) = g.map.xy(at);
        let mutated = d.t::<PromotionType>("PROMOTION_MUTATED");
        let mutations = |g: &Game, u: UnitId| -> Vec<PromotionType> { d.promotions.keys().filter(|&p| d.promotions[p].mutation && g.units[u].has_promotion[p]).collect() };
        // (The flag alone, so that the units have no mutation to pass on.)
        let adept = init_unit(&mut g, us, d.t::<UnitType>("UNIT_ADEPT"), x, y);
        g.units[adept].has_promotion[mutated] = true;
        let own = mutations(&g, adept);
        for _ in 0..10 {
            let how = crate::unit::SummonHow { permanent: false, copy_casters_promotions: true, ability: false, promotion: None };
            let puppet = g.unit_init_summon(adept, d.t::<UnitType>("UNIT_PUPPET"), how);
            assert!(!g.units[puppet].has_promotion[mutated], "the puppet");
            assert!(mutations(&g, puppet).iter().all(|p| own.contains(p)), "the puppet");
            g.unit_kill(puppet, false, None);
        }
        // The Black Mirror's illusion has the mark and the caster's mutations (F1844), and is no
        // unit ever made (F1876).
        let made = g.unit_created_count[g.units[adept].unit_type];
        for _ in 0..10 {
            let before = g.players[us].units.clone();
            spell_mirror(&mut g, adept, &call("spellMirror"));
            let illusion = g.players[us].units.iter().copied().find(|u| !before.contains(u)).expect("an illusion");
            assert!(g.units[illusion].has_promotion[mutated], "the illusion");
            assert_eq!(mutations(&g, illusion), own, "the illusion");
            g.unit_kill(illusion, false, None);
        }
        assert_eq!(g.unit_created_count[g.units[adept].unit_type], made);
        for _ in 0..10 {
            let fed = init_unit(&mut g, us, d.t::<UnitType>("UNIT_WARRIOR"), x, y);
            g.units[fed].has_promotion[mutated] = true;
            let golem = init_unit(&mut g, us, d.t::<UnitType>("UNIT_FLESH_GOLEM"), x, y);
            let had: Vec<PromotionType> = [mutations(&g, golem), mutations(&g, fed)].concat();
            spell_add_to_flesh_golem(&mut g, fed, &call("spellAddToFleshGolem"));
            assert!(g.units[golem].has_promotion[mutated], "the golem");
            assert!(mutations(&g, golem).iter().all(|p| had.contains(p)), "the golem");
            g.unit_kill(golem, false, None);
            g.unit_kill(fed, false, None);
        }
    }

    /// Where a caster stands with nothing but free, unowned land around.
    fn open_land(g: &Game) -> (i32, i32) {
        let free = |q: PlotIdx| {
            !g.plot_is_water(q) && !g.plot_is_peak(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].owner.is_none()
        };
        g.map
            .plot_ids()
            .map(|p| g.map.xy(p))
            .find(|&(x, y)| square(g, x, y, 1).into_iter().all(|(_, _, q)| q.is_some_and(free)))
            .expect("room for the spell")
    }

    /// A transport that dies takes its cargo off the plot in the middle of the spell: the unit
    /// listed after them is reached all the same.
    #[test]
    fn a_transports_cargo_shifts_nobody_out_of_the_grave() {
        let (mut g, _) = started_game();
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ours, theirs, false, None);
        let (x, y) = open_land(&g);
        let at = g.map.plot_xy(x + 1, y).expect("a plot beside the caster");
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        let caster = init_unit(&mut g, us, warrior, x, y);
        let [cargo, transport, last] = [0, 1, 2].map(|_| init_unit(&mut g, them, warrior, x + 1, y));
        g.unit_set_transport_unit(cargo, Some(transport));
        // (Any damage kills these two.)
        for u in [cargo, transport] {
            g.units[u].damage = g.unit_max_hit_points(u) - 1;
        }
        // (The order is what is tested.)
        g.map.plots[at].units = vec![cargo, transport, last];
        spell_call_of_the_grave(&mut g, caster, &call("spellCallOfTheGrave"));
        assert!(!g.units.contains(cargo), "it went down with its transport");
        assert!(g.units[transport].death_delay);
        assert!(g.units[last].damage > 0, "the spell reaches the last unit");
    }

    /// The war Destroy Undead starts moves our own units off the victims' land: the undead listed
    /// after the first are reached all the same.
    #[test]
    fn destroy_undead_reaches_all_the_undead_of_a_tile_when_it_starts_a_war() {
        let (mut g, _) = started_game();
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        g.team_meet(ours, theirs, false);
        let (x, y) = open_land(&g);
        let at = g.map.plot_xy(x + 1, y).expect("a plot beside the caster");
        g.plot_set_owner(at, Some(them), false, false);
        let (warrior, skeleton) = (g.d.t::<UnitType>("UNIT_WARRIOR"), g.d.t::<UnitType>("UNIT_SKELETON"));
        let caster = init_unit(&mut g, us, warrior, x, y);
        let company = init_unit(&mut g, us, warrior, x + 1, y);
        let undead = [0, 1].map(|_| init_unit(&mut g, them, skeleton, x + 1, y));
        g.map.plots[at].units = vec![company, undead[0], undead[1]];
        spell_destroy_undead(&mut g, caster, &call("spellDestroyUndead"));
        assert!(g.at_war(ours, theirs), "the damage starts a war");
        assert_ne!(g.unit_plot(company), at, "our unit leaves their land");
        for u in undead {
            assert!(g.units[u].damage > 0, "each of them is hurt");
        }
    }

    /// Nobody can be the barbarians: in their city the Gibbon would die for nothing.
    #[test]
    fn a_barbarian_leader_is_not_impersonated() {
        let (mut g, at) = started_game();
        let (us, barbarian) = (PlayerId(0), g.barbarian_player());
        let (ours, theirs) = (g.players[us].team, g.barbarian_team());
        g.teams[ours].at_war[theirs] = false;
        g.teams[theirs].at_war[ours] = false;
        let (x, y) = g.map.xy(at);
        g.player_init_city(barbarian, x, y, true, true);
        let gibbon_type = g.d.t::<UnitType>("UNIT_GIBBON");
        let gibbon = init_unit(&mut g, us, gibbon_type, x, y);
        assert_eq!(g.unit_plot(gibbon), at);
        assert_eq!(req_impersonate_leader(&g, gibbon, &call("reqImpersonateLeader")), Some(SpellUnmet::BarbarianCity));
    }

    /// Peace halves the counter itself, whatever its limit, and with the Last Days option too.
    #[test]
    fn peace_halves_the_armageddon_counter() {
        for double in [false, true] {
            let (mut g, at) = started_game();
            g.setup.options[GameOptionType::GAMEOPTION_DOUBLE_GLOBAL_COUNTER] = double;
            let (x, y) = g.map.xy(at);
            let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
            let caster = init_unit(&mut g, PlayerId(0), warrior, x, y);
            (g.global_counter_limit, g.global_counter) = (200, 40);
            make_peace_with_all(&mut g, caster);
            assert_eq!(g.global_counter, 20, "double: {double}");
        }
    }

    /// Both Peace spells need a war that can end: neither is cast in a game of permanent war or peace.
    #[test]
    fn neither_peace_ends_a_permanent_war() {
        let (mut g, at) = started_game();
        let us = PlayerId(0);
        let (ours, theirs) = (g.players[us].team, g.players[PlayerId(1)].team);
        let (x, y) = g.map.xy(at);
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        let caster = init_unit(&mut g, us, warrior, x, y);
        g.map.plots[at].python_active = true;
        let both = |g: &Game| [req_peace(g, caster, &call("reqPeace")), req_peace_seven_pines(g, caster, &call("reqPeaceSevenPines"))];
        assert_eq!(both(&g), [Some(SpellUnmet::NotAtWar); 2]);
        g.team_declare_war(ours, theirs, false, None);
        assert_eq!(both(&g), [None; 2]);
        let fixed = GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE;
        g.setup.options[fixed] = true;
        assert_eq!(both(&g), [Some(SpellUnmet::GameOption(fixed)); 2]);
    }

    /// Under Always War, Peace leaves alone the war between a human and an AI, which would be declared
    /// again at once: a human with no other war cannot cast it, and an AI ends only its wars with
    /// other AIs (the entity audit, F1945).
    #[test]
    fn peace_ends_no_war_that_always_war_declares_again() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 3, "WORLDSIZE_DUEL", 5));
        g.game_init();
        let (human, ai, third) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let (t0, t1, t2) = (g.players[human].team, g.players[ai].team, g.players[third].team);
        g.team_declare_war(t0, t1, false, None);
        g.team_declare_war(t1, t2, false, None);
        assert!(g.at_war(t0, t1) && g.at_war(t1, t2) && !g.at_war(t0, t2));
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let [ours, theirs] = [human, ai].map(|p| {
            let (x, y) = xy(&g, g.players[p].units[0]);
            init_unit(&mut g, p, warrior, x, y)
        });
        let always = GameOptionType::GAMEOPTION_ALWAYS_WAR;
        g.players[human].human = true;
        assert_eq!(req_peace(&g, ours, &call("reqPeace")), None, "without the option");
        g.setup.options[always] = true;
        assert_eq!(req_peace(&g, ours, &call("reqPeace")), Some(SpellUnmet::GameOption(always)));
        assert_eq!(req_peace(&g, theirs, &call("reqPeace")), None, "it has a war with an AI too");
        assert_eq!(g.team_wars_peace_ends(t1), vec![t2]);
        spell_peace(&mut g, theirs, &call("spellPeace"));
        assert!(!g.at_war(t1, t2), "the AIs' war ends");
        assert!(g.at_war(t0, t1), "the human's stays");
        // A vassal's wars are its master's: a peace with a human's vassal alone would not hold.
        g.teams[t2].vassal[t0] = true;
        assert_eq!(g.options_bar_peace(t1, t2), Some(always));
        assert_eq!(g.options_bar_peace(t0, t2), None);
    }

    /// Pillar of Fire may set the forest of its target on fire, never the one two plots off.
    #[test]
    fn pillar_of_fire_burns_its_targets_forest() {
        let (mut g, _) = started_game();
        let d = g.d;
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(ours, theirs, false, None);
        // Chalid's plot, the target west of him and the last corner of the scan, on land, with
        // nobody within 2 plots.
        let land = |p: Option<PlotIdx>| p.filter(|&p| !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].improvement_type.is_none());
        let (x, y, target, corner) = g
            .map
            .plot_ids()
            .find_map(|p| {
                let (x, y) = g.map.xy(p);
                let empty = square(&g, x, y, 2).into_iter().all(|(_, _, q)| q.is_some_and(|q| g.map.plots[q].units.is_empty()));
                land(Some(p)).filter(|_| empty)?;
                Some((x, y, land(g.map.plot_xy(x - 1, y))?, land(g.map.plot_xy(x + 2, y + 2))?))
            })
            .expect("room for the spell");
        let forest = d.t::<FeatureType>("FEATURE_FOREST");
        for p in [target, corner] {
            g.map.plots[p].feature_type = Some(forest);
        }
        let chalid = init_unit(&mut g, us, d.t::<UnitType>("UNIT_CHALID"), x, y);
        let victim = init_unit(&mut g, them, d.t::<UnitType>("UNIT_WARRIOR"), x - 1, y);
        let smoke = d.t::<ImprovementType>("IMPROVEMENT_SMOKE");
        for _ in 0..200 {
            g.unit_set_damage(victim, 0, None);
            spell_pillar_of_fire(&mut g, chalid, &call("spellPillarofFire"));
            assert_eq!(g.map.plots[corner].improvement_type, None, "no fire where nobody fights");
            if g.map.plots[target].improvement_type == Some(smoke) {
                return;
            }
        }
        panic!("the target's forest never caught fire");
    }

    /// A caster that stays in the city keeps his Wall of Stone while he cannot act (a spell with a
    /// delay, Lichdom, held); without him it falls.
    #[test]
    fn an_immobile_caster_keeps_his_wall_of_stone() {
        let (mut g, at) = started_game();
        let d = g.d;
        let us = PlayerId(0);
        let (x, y) = g.map.xy(at);
        let c = g.player_init_city(us, x, y, true, true);
        let adept = init_unit(&mut g, us, d.t::<UnitType>("UNIT_ADEPT"), x, y);
        for p in ["PROMOTION_CHANNELING1", "PROMOTION_EARTH1"] {
            g.unit_set_has_promotion(adept, d.t::<PromotionType>(p), true);
        }
        let wall = d.t::<BuildingType>("BUILDING_WALL_OF_STONE");
        g.city_set_num_real_building(c, wall, 1);
        g.unit_change_immobile_timer(adept, 2);
        g.city_do_turn(c);
        assert_eq!(g.cities[c].num_real_building[wall], 1, "he has not left");
        g.unit_kill(adept, false, None);
        g.city_do_turn(c);
        assert_eq!(g.cities[c].num_real_building[wall], 0, "nobody keeps it");
    }

    #[test]
    fn square_is_x_outer_y_inner_with_null_plots() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1));
        let init = crate::map::MapInitData { grid_w: 4, grid_h: 3, wrap_x: true, ..Default::default() };
        g.map = crate::map::Map::new(d, &init, g.num_players(), g.num_teams());
        let sq = square(&g, 0, 0, 1);
        let coords: Vec<(i32, i32)> = sq.iter().map(|&(x, y, _)| (x, y)).collect();
        assert_eq!(coords, vec![(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 0), (0, 1), (1, -1), (1, 0), (1, 1)]);
        // x wraps, y = -1 is off the map (the NULL plot).
        assert_eq!(sq[0].2, None);
        assert_eq!(sq[1].2, g.map.plot_xy(3, 0));
        assert_eq!(sq[4].2, g.map.plot_xy(0, 0));
        assert!(sq[4].2.is_some());
    }

    #[test]
    fn reassign_player_advanced_swaps_slots() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 3, "WORLDSIZE_DUEL", 1));
        let (old, new) = (PlayerId(0), PlayerId(1));
        g.setup.players[0].human = true;
        g.setup.players[0].slot_status = SlotStatus::Taken;
        g.setup.players[0].handicap = d.ty::<HandicapType>("HANDICAP_DEITY");
        for p in g.player_ids() {
            // Game::new holds placeholder players; size what the test reads (player_init does).
            g.players[p].options = IdxVec::from_elem(false, PlayerOptionType::NUM);
            g.player_update_human(p);
        }
        let opt = PlayerOptionType::PLAYEROPTION_WAIT_END_TURN;
        g.players[old].options[opt] = true;
        let (c_old, c_new) = (g.controllers[old].clone(), g.controllers[new].clone());
        reassign_player_advanced(&mut g, old, new, 7);
        assert!(g.players[new].human && !g.players[old].human);
        assert_eq!(g.setup.players[1].slot_status, SlotStatus::Taken);
        assert_eq!(g.setup.players[0].slot_status, SlotStatus::Computer);
        assert_eq!(g.setup.players[1].handicap, d.ty::<HandicapType>("HANDICAP_DEITY"));
        assert!(g.players[new].options[opt] && !g.players[old].options[opt]);
        assert!(std::sync::Arc::ptr_eq(&g.controllers[new], &c_old));
        assert!(std::sync::Arc::ptr_eq(&g.controllers[old], &c_new));
        assert_eq!(g.players[new].temp_player_timer, 7);
        assert_eq!(g.players[new].real_player, Some(old));
        // Back with no timer (CvPlayer::doTurn when the timer runs out): no new temp player.
        reassign_player_advanced(&mut g, new, old, -1);
        assert!(g.players[old].human && !g.players[new].human);
        assert_eq!(g.players[old].temp_player_timer, 0);
        // The barbarian slot is never reassigned.
        let barbarian = g.barbarian_player();
        reassign_player_advanced(&mut g, old, barbarian, 3);
        assert!(g.players[old].human);
        assert_eq!(g.players[barbarian].temp_player_timer, 0);
    }
}
