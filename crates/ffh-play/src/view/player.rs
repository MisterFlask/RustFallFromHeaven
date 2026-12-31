//! The empire screens (design §4.6): `techs` (the tech tree laid out by prerequisite depth),
//! `civics`, `religions` and `players` (the diplomacy overview of the players the human knows).

use std::collections::BTreeSet;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::raid_war::WarKind;
use ffh_data::*;

use crate::json::Json;
use crate::view::{players_brief, Viewer};

/// The prerequisite depth of every tech: 0 without prerequisites, else one more than its
/// deepest prerequisite (the tech tree's columns).
pub fn tech_depths(d: &GameData) -> Vec<i32> {
    fn depth(d: &GameData, t: TechType, memo: &mut Vec<i32>, stack: &mut Vec<TechType>) -> i32 {
        if memo[t.idx()] >= 0 {
            return memo[t.idx()];
        }
        if stack.contains(&t) {
            return 0; // a cycle in the data: cut it
        }
        stack.push(t);
        let info = &d.techs[t];
        let deepest = info.prereq_and_techs.iter().chain(&info.prereq_or_techs).map(|&p| depth(d, p, memo, stack) + 1).max().unwrap_or(0);
        stack.pop();
        memo[t.idx()] = deepest;
        deepest
    }
    let mut memo = vec![-1; d.techs.len()];
    let mut stack = Vec::new();
    for t in d.techs.keys() {
        depth(d, t, &mut memo, &mut stack);
    }
    memo
}

/// A list of type indices.
fn ids<I: Idx + Copy>(v: &[I]) -> Json {
    Json::Arr(v.iter().map(|&i| Json::idx(i)).collect())
}

/// `techs`: every tech with the human's state (has, can research, progress, cost, turns),
/// its prerequisites, its depth, its help (what it brings the human) and
/// what it unlocks as type indices, known or not (`unlocks`: the help's units, buildings, projects,
/// builds, civics, religions and the mana that counts from it; the screens draw them as icons, the
/// tech inspector lists them), and `reminders`
/// when its help marks a keyword. With `now`, the inspector's costs and turns in this game
/// ([`inspector_numbers`]).
pub fn techs(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let h = v.h;
    let depths = tech_depths(d);
    let current = g.player_get_current_research(h);
    let seafaring = d.ty::<TechType>("TECH_SEAFARING");
    let out = d.techs.keys().map(|t| {
        let info = &d.techs[t];
        let has = g.teams[v.team].has_tech[t];
        let can = g.player_can_research(h, t);
        let un = crate::view::help::tech::unlocks(g, h, t);
        let help = crate::view::help::tech::tech_help_with(g, h, t, &un);
        // The reminders of the keywords its help marks (the Mana of a sphere's technology).
        let keys = crate::view::keywords::in_text(d, &help);
        let mut j = crate::jobj! {
            "tech" => Json::idx(t),
            "has" => has,
            "can_research" => can,
            "researching" => current == Some(t),
            "queued" => g.players[h].research_queue.iter().position(|&q| q == t),
            "progress" => g.teams[v.team].research_progress[t],
            "cost" => g.team_get_research_cost(v.team, t),
            "turns" => if can && !has { Json::from(g.player_get_research_turns_left(h, t, true)) } else { Json::Null },
            "and" => Json::Arr(info.prereq_and_techs.iter().map(|&p| Json::idx(p)).collect()),
            "or" => Json::Arr(info.prereq_or_techs.iter().map(|&p| Json::idx(p)).collect()),
            "depth" => depths[t.idx()],
            // The tech-specific research multipliers (`player_research_modifier_parts`, percent):
            // known by civilizations met and known alternative prerequisites (added to 100), a
            // held unique feature and Inspiration (each multiplying), and the total.
            "research_mods" => {
                let m = g.player_research_modifier_parts(h, t);
                crate::jobj! { "others" => m.known_by_others, "prereqs" => m.known_prereqs, "feature" => m.feature, "inspired" => m.inspired, "total" => m.total }
            },
            // Inspiration (docs/PORTING.md, "Inspiration"): one of the human's Inspired techs
            // (`inspired_target`), or in the chain of one (`inspired`: researched faster).
            "inspired" => g.player_is_inspired(h, t),
            "inspired_target" => !has && g.players[h].inspired.contains(&t),
            // Off the tree: disabled in the data, or a tech the human lacks and its civilization
            // can never research (Seafaring for all but the Lanun).
            "disabled" => info.disable || (!has && never_for_civ(g, h, t, seafaring)),
            // No research order takes it, whatever is known (the rules' refusal: another state
            // religion's, a religion's tech for the agnostic or with that religion off, ...).
            "barred" => !has && g.player_ever_research_refusal(h, t).is_some(),
            // What it brings the human (C++ `setTechHelp`), for the research screens' tooltips.
            "help" => help,
            "unlocks" => crate::jobj! {
                "units" => ids(&un.units),
                "buildings" => ids(&un.buildings),
                "projects" => ids(&un.projects),
                "builds" => ids(&un.builds),
                "civics" => ids(&un.civics),
                "religions" => ids(&un.religions),
                "mana" => ids(&un.mana),
            },
        };
        if !keys.is_empty() {
            j.set("reminders", crate::view::keywords::reminders(d, keys));
        }
        j
    });
    crate::jobj! {
        "current" => Json::opt_idx(current),
        "queue" => Json::Arr(g.players[h].research_queue.iter().map(|&t| Json::idx(t)).collect()),
        "rate" => g.player_calculate_research_rate(h, None),
        "techs" => Json::Arr(out.collect()),
        "inspiration" => inspiration(v),
        "lanes" => tech_lanes(v),
        "now" => inspector_numbers(v),
    }
}

/// What the tech inspector's tiles show as this game has it (the `data` tables hold the rows, made
/// for the Normal speed): by kind and index, the cost of a unit, a building and a project to the
/// human now (the row's own where it is not built), and the resources that speed a building up; a build's turns at 100 work a turn, on ground
/// that adds none; an improvement's turns to its next stage, worked, at the human's rate; and a
/// civic's anarchy when switched to alone.
fn inspector_numbers(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let h = v.h;
    let list = |values: Vec<i32>| Json::Arr(values.into_iter().map(Json::from).collect());
    fn cost(raw: i32, now: impl FnOnce() -> i32) -> i32 {
        if raw > 0 { now() } else { raw }
    }
    let build_percent = d.game_speeds[g.game_speed_type()].build_percent;
    let rate = g.player_get_improvement_upgrade_rate(h).max(1);
    let civics = &g.players[h].civics;
    let anarchy = |c: CivicType| match d.civics[c].civic_option_type {
        Some(o) if civics[o] != Some(c) => {
            let mut changed = civics.clone();
            changed[o] = Some(c);
            g.player_get_civic_anarchy_length(h, &changed)
        }
        _ => 0,
    };
    crate::jobj! {
        "UnitType" => list(d.units.keys().map(|u| cost(d.units[u].production_cost, || g.player_get_production_needed_unit(h, u))).collect()),
        "BuildingType" => list(d.buildings.keys().map(|b| cost(d.buildings[b].production_cost, || g.player_get_production_needed_building(h, b))).collect()),
        "ProjectType" => list(d.projects.keys().map(|p| cost(d.projects[p].production_cost, || g.player_get_production_needed_project(h, p))).collect()),
        "BuildType" => list(d.builds.keys().map(|b| ((d.builds[b].time * build_percent / 100 + 99) / 100).max(1)).collect()),
        "ImprovementType" => list(d.improvements.keys().map(|i| (g.improvement_upgrade_time(i) + rate - 1) / rate).collect()),
        "CivicType" => list(d.civics.keys().map(anarchy).collect()),
        // The buildings a resource speeds up (`view::speeds`).
        "speeds" => Json::Arr(d.buildings.keys().filter(|&b| d.buildings[b].bonus_production_modifier.iter().any(|&n| n != 0)).map(|b| {
            crate::jobj! { "building" => Json::idx(b), "rows" => crate::view::speeds::building(v, b, None) }
        }).collect()),
    }
}

/// Whether player `p` can never research `t` because of its civilization: a tech its
/// civilization is barred from, or Seafaring outside the Lanun (the rules' `cannotResearch`).
fn never_for_civ(g: &Game, p: PlayerId, t: TechType, seafaring: Option<TechType>) -> bool {
    use ffh_core::player::economy::EverResearchRefusal as R;
    match g.player_ever_research_refusal(p, t) {
        Some(R::Civilization(_)) => true,
        Some(R::Script) => seafaring == Some(t),
        _ => false,
    }
}

/// The human's Inspiration (docs/PORTING.md, "Inspiration"): its Inspired techs (`techs`: each
/// with the research left on its chain, `left`, the techs of the chain, `chain`, and the turns it
/// would take at the current rate, `turns`), the percent they research faster, the turn of the next
/// draw (`next`) and the keyword's reminder.
pub fn inspiration(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let h = v.h;
    let team = v.team;
    let rate = g.player_calculate_research_rate(h, None).max(0) as i64;
    let techs: Vec<Json> = g.players[h]
        .inspired
        .iter()
        .map(|&t| {
            let has = g.team_is_has_tech(team, Some(t));
            let chain = g.player_inspiration_chain(h, t);
            // The research left at the Inspired rate (the chain's every tech is Inspired).
            let left: i64 = chain.iter().map(|&c| g.team_get_research_left(team, c).max(0) as i64).sum();
            let pct = 100 + g.player_tech_research_bonus_percent(h, t).max(0) as i64;
            let turns = if has || rate <= 0 { Json::Null } else { Json::from((left * 100 + rate * pct - 1) / (rate * pct)) };
            crate::jobj! {
                "tech" => Json::idx(t),
                "has" => has,
                "left" => left,
                "turns" => turns,
                "chain" => ids(&chain),
            }
        })
        .collect();
    let keyword = d.t::<KeywordType>("KEYWORD_INSPIRED");
    crate::jobj! {
        "techs" => Json::Arr(techs),
        "percent" => d.defines.inspiration_percent,
        "next" => g.player_inspiration_next_turn(h),
        "reminders" => crate::view::keywords::reminders(d, [keyword]),
    }
}

/// The tech tree's lanes (`tech_lanes.jsonc`; layout only): each lane's techs (with the tech the
/// human's alignment adds) and its capstones, in data order.
pub fn tech_lanes(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let alignment = g.players[v.h].alignment;
    Json::Arr(
        d.tech_lanes
            .keys()
            .map(|lane| {
                let info = &d.tech_lanes[lane];
                let mut techs = info.techs.clone();
                if let Some(t) = alignment.and_then(|a| info.alignment_techs[a]) {
                    if !techs.contains(&t) {
                        techs.push(t);
                    }
                }
                crate::jobj! {
                    "lane" => Json::idx(lane),
                    "techs" => ids(&techs),
                    "capstones" => ids(&info.capstones),
                }
            })
            .collect(),
    )
}

/// `civics`: each civic option with the current civic and every civic's availability, upkeep
/// and the anarchy a switch to it alone would cost. With `with` (civics to try, merged over the
/// current ones as `update_civics` merges them) also `proposed`: the merged civics, whether
/// `update_civics` would take them (every new civic `canDoCivics`, and `canRevolution` of the
/// set), and the set's anarchy and upkeep (the civics screen's totals, CvCivicsScreen.py).
pub fn civics(v: &Viewer, with: &[CivicType]) -> Json {
    let mut j = civics_screen(v);
    if !with.is_empty() {
        let g = v.g;
        let d = g.d;
        let h = v.h;
        let mut set = g.players[h].civics.clone();
        let mut valid = true;
        let mut seen = Vec::new();
        for &c in with {
            match d.civics[c].civic_option_type {
                Some(o) => {
                    if seen.contains(&o) || (set[o] != Some(c) && !g.player_can_do_civics(h, Some(c))) {
                        valid = false;
                    }
                    seen.push(o);
                    set[o] = Some(c);
                }
                None => valid = false,
            }
        }
        let changed = set != g.players[h].civics;
        valid = valid && changed && g.player_can_revolution(h, Some(&set));
        // Why a change cannot be made (the check that refuses it, as `update_civics` says it).
        let why = if changed && !valid { crate::view::reasons::civics_change_refusal(g, h, with) } else { None };
        // This game's governors (docs/GOVERNORS.md): a governed civic governs every city; leaving
        // one changes no city.
        let govern_after = set.iter().flatten().any(|&c| d.civics[c].governed);
        let rule_change = match (g.player_civics_govern(h), govern_after) {
            (false, true) => Json::from("governed"),
            (true, false) => Json::from("stay"),
            _ => Json::Null,
        };
        let cities = g.player_num_real_cities(h);
        // This game's military civic (docs/MUSTER.md, section 5): adopting it commissions armies
        // now, leaving it ends every commission.
        let commission_after = set.iter().flatten().any(|&c| d.civics[c].commissions);
        let commission_change = match (g.player_commission_civic(h).is_some(), commission_after) {
            (false, true) => {
                let n = g.player_commissions_on_adoption(h);
                Json::from(format!("{n} {} will be formed.", if n == 1 { "army" } else { "armies" }))
            }
            (true, false) => {
                let n = g.player_commissions(h);
                Json::from(format!("{n} {} will be dissolved.", if n == 1 { "army" } else { "armies" }))
            }
            _ => Json::Null,
        };
        let proposed = crate::jobj! {
            "civics" => Json::Arr(set.iter().map(|&c| Json::opt_idx(c)).collect()),
            "changed" => changed,
            "valid" => valid,
            "why" => why,
            "anarchy" => if changed { g.player_get_civic_anarchy_length(h, &set) } else { 0 },
            "upkeep" => g.player_get_civic_upkeep(h, Some(&set), false),
            // `governed`: every city will be run by a governor; `stay`: a governed civic is left
            // and every city stays as it is; null: no change of who runs them. `cities`: the
            // human's cities (outposts not counted).
            "rule_change" => rule_change,
            "cities" => cities,
            // The military civic adopted or left: `3 armies will be formed.`, `3
            // armies will be dissolved.`; null for no change.
            "commission_change" => commission_change,
            "support_change" => support_preview(g, h, &set),
        };
        j.set("proposed", proposed);
    }
    j
}

fn soldier_support(g: &Game, p: PlayerId, rate: i32) -> Json {
    if rate <= 0 {
        return Json::Null;
    }
    let b = g.player_unit_cost_with_soldier_support(p, rate);
    let when = if g.player_is_anarchy(p) || g.players[p].disable_production > 0 { "When production resumes" } else { "Current army" };
    Json::from(format!("{when} · {} of {} support slots used · {} gold saved per turn before inflation.",
        b.supported_soldiers, b.soldier_support_limit, b.soldier_support_saved))
}

/// A proposed switch into or out of soldier support, at today's population and army size.
/// Only this explicit preview needs a copy. Applying the selected set there uses the actual
/// city maintenance (including colony caps), commission and training rules without a revolution.
fn support_preview(g: &Game, p: PlayerId, set: &IdxVec<CivicOptionType, Option<CivicType>>) -> Json {
    let d = g.d;
    let rate = |civics: &IdxVec<CivicOptionType, Option<CivicType>>| -> i32 {
        civics.iter().flatten().map(|&c| d.civics[c].soldier_support_per_city).sum()
    };
    let before = rate(&g.players[p].civics);
    let after = rate(set);
    if before == after || g.player_is_anarchy(p) || g.players[p].disable_production > 0 {
        return Json::Null;
    }
    let mut proposed = g.scratch_copy();
    for (option, &civic) in set.iter_enumerated() {
        proposed.player_set_civics(p, option, civic);
    }
    let (sharing, other) = if after > 0 { (&proposed, g) } else { (g, &proposed) };
    let bill = proposed.player_calculate_unit_cost_breakdown(p);
    let mut training = Vec::new();
    for u in d.units.keys().filter(|&u| d.units[u].prereq_building_class.is_some()) {
        let cities = sharing.players[p].cities.iter().filter(|&&c| {
            sharing.city_training_source(c, u).is_some_and(|s| s != c)
                && sharing.city_check_empire_order(p, c, OrderType::ORDER_TRAIN, u.idx() as i32).is_ok()
                && !other.city_can_train(c, u, false, false, false, false)
        }).count();
        if cities > 0 {
            training.push(crate::jobj! { "unit" => Json::idx(u), "cities" => cities });
        }
    }
    crate::jobj! {
        "gaining" => after > 0,
        "supported" => bill.supported_soldiers,
        "limit" => bill.soldier_support_limit,
        "saved" => bill.soldier_support_saved,
        "maintenance" => g.player_get_total_maintenance(p),
        "new_maintenance" => proposed.player_get_total_maintenance(p),
        "units" => g.player_calculate_unit_cost(p),
        "new_units" => bill.cost,
        "training" => Json::Arr(training),
    }
}

fn civics_screen(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let h = v.h;
    let pl = &g.players[h];
    let options = d.civic_options.keys().map(|o| {
        let civics = d.civics.keys().filter(|&c| d.civics[c].civic_option_type == Some(o)).map(|c| {
            let mut changed = pl.civics.clone();
            changed[o] = Some(c);
            let available = g.player_can_do_civics(h, Some(c));
            crate::jobj! {
                "civic" => Json::idx(c),
                "current" => pl.civics[o] == Some(c),
                "available" => available,
                // Why it cannot be adopted (the checks of C++ `canDoCivics`), as text.
                "requires" => if available { Json::Arr(Vec::new()) } else { Json::Arr(civic_requires(g, h, c).into_iter().map(Json::from).collect()) },
                // What it does, without the requirements `requires` says (the data's `effects`
                // has them all).
                "help" => crate::view::help::civic::effects_without_requirements(d, c),
                "soldier_support" => soldier_support(g, h, d.civics[c].soldier_support_per_city),
                "upkeep" => g.player_get_single_civic_upkeep(h, Some(c), false),
                "anarchy" => if pl.civics[o] == Some(c) { 0 } else { g.player_get_civic_anarchy_length(h, &changed) },
            }
        });
        crate::jobj! { "option" => Json::idx(o), "current" => Json::opt_idx(pl.civics[o]), "civics" => Json::Arr(civics.collect()) }
    });
    crate::jobj! {
        "options" => Json::Arr(options.collect()),
        "can_revolution" => g.player_can_revolution(h, None),
        "revolution_timer" => pl.revolution_timer,
        "anarchy" => pl.anarchy_turns,
        "upkeep" => g.player_get_civic_upkeep(h, None, false),
    }
}

/// Why player `p` cannot adopt civic `c`: the checks of C++ `CvPlayer::canDoCivics` that fail,
/// in its order (ffh-core's `player_civic_refusals`), as lines ("Requires Code of Laws", "Only
/// while at war", ...); empty when it can be adopted.
pub fn civic_requires(g: &ffh_core::game::Game, p: PlayerId, c: CivicType) -> Vec<String> {
    g.player_civic_refusals(p, c).into_iter().map(|r| crate::view::reasons::civic_refusal_text(g, r)).collect()
}

/// `religions`: the state religion, conversion, and every religion's founding and holy city (as
/// far as the human has revealed it); a religion a game option removed is left out.
pub fn religions(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let h = v.h;
    let pl = &g.players[h];
    let out = d.religions.keys().filter(|&r| !g.is_religion_disabled(r)).map(|r| {
        let holy = g.get_holy_city(r).filter(|&c| v.city_revealed(c));
        crate::jobj! {
            "religion" => Json::idx(r),
            "founded" => g.is_religion_founded(r),
            "holy_city" => holy,
            "our_holy_city" => g.player_has_holy_city(h, r),
            "our_cities" => pl.cities.iter().filter(|&&c| g.cities[c].has_religion[r]).count(),
            "can_convert" => g.player_can_convert(h, Some(r)),
        }
    });
    crate::jobj! {
        "state_religion" => Json::opt_idx(g.player_get_state_religion(h)),
        "can_convert_none" => g.player_can_convert(h, None),
        "conversion_timer" => pl.conversion_timer,
        "anarchy" => g.player_get_religion_anarchy_length(h),
        "religions" => Json::Arr(out.collect()),
    }
}

/// The items of a deal as `[{item, data}]`.
pub fn trades_json(list: &[ffh_core::structs::TradeData]) -> Json {
    Json::Arr(list.iter().map(|t| crate::jobj! { "item" => Json::idx(t.item_type), "data" => t.data }).collect())
}

/// `players`: the view's player list, plus each player's deals with the human (with whether the
/// human may cancel each now, else in how many turns: `cancel_in`, 0 for never), whether the
/// human can declare war on it, and its leader's current traits (`leader_now`; the human's own:
/// `my_leader`).
pub fn players(v: &Viewer) -> Json {
    let g = v.g;
    let Json::Arr(mut list) = players_brief(v) else { unreachable!() };
    for j in &mut list {
        let p = PlayerId(j.get("id").and_then(Json::as_i64).unwrap_or(0) as u8);
        let t = g.players[p].team;
        let deals: Vec<Json> = g
            .deals
            .iter()
            .filter_map(|(id, deal)| {
                let (ours, theirs) = if (deal.first_player, deal.second_player) == (v.h, p) {
                    (&deal.first_trades, &deal.second_trades)
                } else if (deal.first_player, deal.second_player) == (p, v.h) {
                    (&deal.second_trades, &deal.first_trades)
                } else {
                    return None;
                };
                // When the human may cancel it (Civ4: after `PEACE_TREATY_LENGTH` turns); never for
                // a vassal deal (vassals are permanent, docs/VASSALS.md), so no count runs for it
                // and its row says why (`permanent`).
                let cancelable = g.deal_is_cancelable(id, Some(v.h));
                let permanent = g.deal_is_uncancelable_vassal_deal(id, Some(v.h));
                let cancel_in = if cancelable || permanent { 0 } else { g.deal_turns_to_cancel(id, Some(v.h)).max(0) };
                let mut dj = crate::jobj! { "deal" => id, "we_give" => trades_json(ours), "they_give" => trades_json(theirs), "turn" => deal.initial_game_turn, "cancelable" => cancelable, "cancel_in" => cancel_in };
                if permanent {
                    dj.set("permanent", crate::command::VASSAL_PERMANENT);
                }
                Some(dj)
            })
            .collect();
        j.set("deals", Json::Arr(deals));
        let can_war = t != v.team && g.team_can_declare_war(v.team, t);
        j.set("can_declare_war", can_war);
        // Who the war brings in for certain, by the vassal rules (the war dialog's `At war with
        // you as well: ..` and `Your vassals join: ..`): its vassals (a vassal's: its master and
        // the master's other vassals) and the human's, labels in player order; empty when it
        // cannot be declared.
        let (against, join) = if can_war { war_parties(g, v.team, t, None, WarKind::War) } else { (Vec::new(), Vec::new()) };
        j.set("war_against", party_labels(g, &against));
        j.set("war_join", party_labels(g, &join));
        // What the declaration costs with them (the owner's decision, 2026-11-18): the war dialog's
        // `They remember it: attitude toward you -1 (fades).` (null when nothing).
        j.set("war_memory", if can_war { war_memory(g, v.h, t, &against) } else { None });
        // Casus belli (docs/RAIDS.md, section 14): the war question's lines on it and the pacts
        // (`view::casus_belli::declare_lines`, empty when it cannot be declared); the casus belli
        // held either way (null for none); the standing in a war of conquest (null for none).
        j.set("declare_standing", if can_war { crate::view::casus_belli::declare_json(g, v.h, t) } else { Json::Arr(Vec::new()) });
        j.set("casus_belli", crate::view::casus_belli::relation(g, v.team, t));
        j.set("standing", crate::view::casus_belli::standing(g, v.team, t));
        // The hold of its capital and `Demand capitulation` (docs/VASSALS.md, section 7).
        j.set("capitulation", crate::view::capitulation::relation(g, v.h, t));
        // The raid war (docs/RAIDS.md, 13.14): in one, declaring war turns it into a war (the
        // war dialog's line); its relation and state (`view::raid_war::relation`, null in none);
        // `Declare a raid` and its question, offered while not at war (`view::raid_war::declare`).
        let raid = t != v.team && g.team_in_raid_war(v.team, t);
        j.set("war_escalates", if raid && can_war { Json::from(format!("The raid war on {} becomes a war.", crate::view::raid_war::the(g, t))) } else { Json::Null });
        j.set("raid_war", crate::view::raid_war::relation(g, v.team, t));
        // A truce (a raid war's quiet end, a card): the turn it holds until; null for none.
        j.set("truce_until", if t != v.team && g.team_has_truce(v.team, t) { Json::from(g.teams[v.team].truce_until[t]) } else { Json::Null });
        let at_war = t != v.team && g.teams[v.team].at_war[t];
        j.set("raid_declare", if t != v.team && !at_war && g.players[p].alive && !g.player_is_barbarian(p) && !g.player_is_crusade_host(p) { crate::view::raid_war::declare(g, v.h, t) } else { Json::Null });
        // A crusade's Host (docs/CRUSADE.md): an army, not a civilization to talk to.
        j.set("crusade_host", g.player_is_crusade_host(p));
        j.set("leader_now", leader_now(g, p));
    }
    crate::jobj! { "me" => v.h, "my_leader" => leader_now(g, v.h), "players" => Json::Arr(list) }
}

/// Player `p`'s leader as it is now, for its tooltip and the human's own line: `traits` (their
/// names), `help` (`help::civ::player_leader_help` without the name, which is the tooltip's title;
/// the static data's is what the leader starts with) and its keywords' `reminders`. Null without a
/// leader.
fn leader_now(g: &Game, p: PlayerId) -> Json {
    let d = g.d;
    let (Some(l), Some(help)) = (g.player_get_leader_type(p), crate::view::help::civ::player_leader_help(g, p)) else { return Json::Null };
    let help = crate::view::help::civ::without_name(help, &crate::names::display(d, l));
    let traits: Vec<Json> = d.traits.keys().filter(|&t| g.players[p].traits[t]).map(|t| Json::from(crate::names::display(d, t).into_owned())).collect();
    let strategy = crate::names::text(d, &d.leader_heads[l].base.strategy);
    let keys = crate::view::keywords::of_entry(d, "LeaderHeadType", l.idx(), &[help.as_str(), strategy]);
    let reminders = crate::view::keywords::reminders(d, keys);
    crate::jobj! { "traits" => Json::Arr(traits), "help" => help, "reminders" => reminders }
}

/// The teams a war between teams `t` and `other` brings in, as `team_declare_war` propagates it
/// by the vassal rules (a vassal is at war with its master's enemies, and a war on a vassal is a
/// war on its master): `(against, join)`, the teams
/// newly at war with `t` other than `other` (the target's vassals), and those newly at war with
/// `other` other than `t` (`t`'s own vassals), by team id. As the rules: no war reaches a crusade's
/// Host nor crosses a truce. `gone`: a vassal team that has left its master before the war (it
/// is in neither list). Defensive pacts are left out:
/// the human does not see the others' pacts (the war dialog says they may bring others in). The
/// same holds with casus belli (docs/RAIDS.md, section 14): which partners would answer is not
/// shown either.
/// `kind`: the declaration's (docs/RAIDS.md, 13.3-13.4): a war (`WarKind::War`) also reaches the
/// pairs in a raid war, which it escalates; a raid war (`WarKind::Raid`) reaches pairs at peace
/// only.
pub fn war_parties(g: &Game, t: TeamId, other: TeamId, gone: Option<TeamId>, kind: WarKind) -> (Vec<TeamId>, Vec<TeamId>) {
    let is_vassal = |v: TeamId, m: TeamId| Some(v) != gone && g.teams[v].vassal[m];
    let pair = |a: TeamId, b: TeamId| (a.min(b), a.max(b));
    let at_war = |a: TeamId, b: TeamId| if kind == WarKind::Raid { g.teams[a].at_war[b] } else { g.team_at_full_war(a, b) };
    let mut new: BTreeSet<(TeamId, TeamId)> = BTreeSet::new();
    let mut todo = vec![(t, other)];
    while let Some((a, b)) = todo.pop() {
        if a == b || g.team_is_crusade_host(a) || g.team_is_crusade_host(b) || g.team_has_truce(a, b) || at_war(a, b) || !new.insert(pair(a, b)) {
            continue;
        }
        for o in g.team_ids() {
            if o == a || o == b || !g.team_is_alive(o) {
                continue;
            }
            if is_vassal(o, b) || is_vassal(b, o) {
                todo.push((a, o));
            } else if is_vassal(o, a) || is_vassal(a, o) {
                todo.push((o, b));
            }
        }
    }
    let against = g.team_ids().filter(|&x| x != other && x != t && new.contains(&pair(t, x))).collect();
    let join = g.team_ids().filter(|&y| y != t && y != other && new.contains(&pair(y, other))).collect();
    (against, join)
}

/// The players of `teams` as the screens name a party (by its civilization, `the Svartalfar`, or
/// the name it took, `Malakim`), alive, in player order.
pub fn party_labels(g: &Game, teams: &[TeamId]) -> Json {
    Json::Arr(g.player_ids().into_iter().filter(|&p| g.players[p].alive && teams.contains(&g.players[p].team)).map(|p| Json::from(party_label(g, p))).collect())
}

/// Player `p` as the screens name a party: `Malakim` (a name of its own), `the Svartalfar`.
fn party_label(g: &Game, p: PlayerId) -> String {
    let short = g.player_get_civilization_short_description(p);
    let own = &g.setup.players[p.idx()].civ_description;
    if own.is_empty() || *own == short {
        format!("the {short}")
    } else {
        own.clone()
    }
}

/// The war dialog's line of what declaring war on team `t` costs with it (the owner's decision,
/// 2026-11-18): its leader remembers it (`MEMORY_DECLARED_WAR`, which fades) and its attitude
/// toward the human `h` moves by ffh-ai's `memory_added`: `They remember it: attitude toward you
/// -1 (fades).`; the parties the vassal rules bring in (`against`, [`war_parties`]) each remember
/// it too, and those it moves are named: ` So do the Svartalfar and Malakim.` Null when it moves
/// nothing (a human leader, the cap).
pub fn war_memory(g: &Game, h: PlayerId, t: TeamId, against: &[TeamId]) -> Option<String> {
    use ffh_ai::diplomacy::memory_added;
    let war = MemoryType::MEMORY_DECLARED_WAR;
    let leader = g.team_get_leader_id(t)?;
    let n = memory_added(g, leader, h, war);
    if n == 0 {
        return None;
    }
    let also: Vec<String> = g.player_ids().filter(|&p| g.players[p].alive && against.contains(&g.players[p].team) && memory_added(g, p, h, war) != 0).map(|p| party_label(g, p)).collect();
    let signed = if n > 0 { format!("+{n}") } else { n.to_string() };
    let mut line = format!("They remember it: attitude toward you {signed} (fades).");
    if !also.is_empty() {
        line.push_str(&format!(" So do {}.", crate::names::and_list(&also)));
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use ffh_data::*;

    #[test]
    fn discovery_preserves_effects_and_counts_repeatable_research() {
        use crate::view::{help::tech::tech_help, me, Viewer};
        use ffh_core::{game::Game, ids::PlayerId, setup::GameSetup};
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        g.autorun = true;
        g.game_init();
        let p = PlayerId(0);
        let team = g.players[p].team;
        let fishing = d.t::<TechType>("TECH_FISHING");
        let future = d.t::<TechType>("TECH_FUTURE_TECH");
        g.team_set_has_tech(team, fishing, true, Some(p), false, false);
        assert!(g.team_is_water_work(team));
        assert!(tech_help(&g, p, fishing).contains(crate::names::text(d, "TXT_KEY_MISC_WATER_WORK")));
        for count in 1..=2 {
            g.team_set_has_tech(team, future, true, Some(p), false, false);
            let view = me(&Viewer::new(&g, p, false));
            let known = view.get("tech_counts").unwrap();
            assert_eq!(known.get(&fishing.idx().to_string()).unwrap().as_i64(), Some(1));
            assert_eq!(known.get(&future.idx().to_string()).unwrap().as_i64(), Some(count));
        }
    }

    /// The Inspired keyword's reminder states the defines' numbers (the text is data, the numbers
    /// rules: a changed define must change the text too).
    #[test]
    fn the_inspired_reminder_states_the_defines() {
        let d = ffh_data::global();
        let text = crate::view::keywords::reminder(d, d.t::<KeywordType>("KEYWORD_INSPIRED"));
        let defs = &d.defines;
        for part in [
            format!("{}% faster", defs.inspiration_percent),
            format!("draws {} Inspired techs", defs.inspiration_count),
            format!("on turn {} ", defs.inspiration_first_turn),
            format!("every {} turns", defs.inspiration_window_turns),
        ] {
            assert!(text.contains(&part), "{part:?} not in {text:?}");
        }
    }
}
