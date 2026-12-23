//! What a civilization, a leader and a trait bring (the new-game screen's help): C++
//! `CvGameTextMgr::parseCivInfos`, `parseLeaderTraits` and `parseTraits`, as the civilization
//! picker shows them (not the Dawn of Man screen's short form).

use ffh_core::game::Game;
use ffh_core::ids::PlayerId;
use ffh_data::*;

use super::{finish, list_help, txt, Arg, COMMERCE_ICONS, NEWLINE, YIELD_ICONS};
use crate::names::display;

/// C++ `isWorldUnitClass`.
fn world_unit_class(d: &GameData, c: UnitClassType) -> bool {
    d.unit_classes[c].max_global_instances != -1
}

/// C++ `isWorldWonderClass`.
fn world_wonder_class(d: &GameData, c: BuildingClassType) -> bool {
    d.building_classes[c].max_global_instances != -1
}

/// Unit `class`'s unit for `civ` (the class default without a civilization).
fn civ_unit(d: &GameData, civ: Option<CivilizationType>, class: UnitClassType) -> Option<UnitType> {
    let default = d.unit_classes[class].default_unit_index;
    match civ {
        Some(c) => d.civilizations[c].civilization_units(class, default),
        None => default,
    }
}

fn civ_building(d: &GameData, civ: Option<CivilizationType>, class: BuildingClassType) -> Option<BuildingType> {
    match civ {
        Some(c) => d.civilizations[c].civilization_buildings(class, &d.building_classes),
        None => d.building_classes[class].default_building_index,
    }
}

/// What trait `t` gives (C++ `parseTraits` with `bDawnOfMan` false): its name, then its effects,
/// each on its own indented line; `civ` picks the units and buildings it speeds up. Every field of
/// the trait is either described here or named as not shown, so that a new field cannot go
/// unnoticed (the build fails until it is listed).
pub fn trait_help(d: &GameData, t: TraitType, civ: Option<CivilizationType>) -> String {
    trait_lines(d, t, civ, false)
}

/// [`trait_help`], its name marked `(permanent)` when `permanent` (an Adaptive leader's trait that
/// the choice of a new one does not replace).
fn trait_lines(d: &GameData, t: TraitType, civ: Option<CivilizationType>, permanent: bool) -> String {
    let TraitInfo {
        base,
        short_description: _,
        health,
        happiness,
        max_anarchy,
        upkeep_modifier,
        level_experience_modifier,
        great_people_rate_modifier,
        great_general_rate_modifier,
        domestic_great_general_rate_modifier,
        max_global_building_production_modifier: global_wonders,
        max_team_building_production_modifier: team_wonders,
        max_player_building_production_modifier: national_wonders,
        adaptive,
        agnostic,
        assimilation,
        barbarian_ally,
        ignore_food,
        insane,
        // Whether the Adaptive trait may pick it: not what the trait does.
        selectable: _,
        sprawling,
        free_xp_from_combat,
        max_cities,
        pillaging_gold,
        starting_gold,
        summon_duration,
        upgrade_cost_modifier,
        extra_yield_threshold,
        trade_yield_modifier,
        commerce_change,
        commerce_modifier,
        free_promotion,
        free_promotion_unit_combat,
        summon_multiplier,
        unit_rush_gold,
        // The perk traits' keys (docs/ROLLED_PERKS.md): nothing applies a perk, and a perk is no
        // leader's trait and never selectable, so no help shows them.
        house_perk_tier: _,
        house_perk_family: _,
        house_requires_coastal: _,
        house_yield_modifier: _,
        house_commerce_modifier: _,
        house_great_people_rate_modifier: _,
        house_distance_maintenance_modifier: _,
        house_num_cities_maintenance_modifier: _,
        house_free_experience: _,
        house_unit_combat_free_experience: _,
        house_unit_combat_free_promotions: _,
        house_unit_combat_production_modifier: _,
        house_wonder_production_modifier: _,
        house_ritual_production_modifier: _,
    } = &d.traits[t];
    let mut b = String::new();
    b.push_str(NEWLINE);
    b.push_str(&format!("[COLOR_ALT_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", display(d, t)));
    if permanent {
        b.push_str(&txt(d, "TXT_KEY_TRAIT_PERMANENT", &[]));
    }
    let help = crate::names::text(d, &base.help);
    if !base.help.is_empty() && help != base.help {
        b.push_str(help);
    }
    let add = |b: &mut String, key: &str, args: &[Arg]| b.push_str(&txt(d, key, args));
    if *health != 0 {
        add(&mut b, "TXT_KEY_TRAIT_HEALTH", &[Arg::N(*health)]);
    }
    if *happiness != 0 {
        add(&mut b, "TXT_KEY_TRAIT_HAPPINESS", &[Arg::N(*happiness)]);
    }
    if *max_anarchy != -1 {
        if *max_anarchy == 0 {
            add(&mut b, "TXT_KEY_TRAIT_NO_ANARCHY", &[]);
        } else {
            add(&mut b, "TXT_KEY_TRAIT_MAX_ANARCHY", &[Arg::N(*max_anarchy)]);
        }
    }
    if *upkeep_modifier != 0 {
        add(&mut b, "TXT_KEY_TRAIT_CIVIC_UPKEEP_MODIFIER", &[Arg::N(*upkeep_modifier)]);
    }
    if *level_experience_modifier != 0 {
        add(&mut b, "TXT_KEY_TRAIT_CIVIC_LEVEL_MODIFIER", &[Arg::N(*level_experience_modifier)]);
    }
    if *great_people_rate_modifier != 0 {
        add(&mut b, "TXT_KEY_TRAIT_GREAT_PEOPLE_MODIFIER", &[Arg::N(*great_people_rate_modifier)]);
    }
    if *great_general_rate_modifier != 0 {
        add(&mut b, "TXT_KEY_TRAIT_GREAT_GENERAL_MODIFIER", &[Arg::N(*great_general_rate_modifier)]);
    }
    if *domestic_great_general_rate_modifier != 0 {
        add(
            &mut b,
            "TXT_KEY_TRAIT_DOMESTIC_GREAT_GENERAL_MODIFIER",
            &[Arg::N(*domestic_great_general_rate_modifier)],
        );
    }
    if *global_wonders != 0 || *team_wonders != 0 || *national_wonders != 0 {
        if global_wonders == team_wonders && global_wonders == national_wonders {
            add(&mut b, "TXT_KEY_TRAIT_WONDER_PRODUCTION_MODIFIER", &[Arg::N(*global_wonders)]);
        } else {
            if *global_wonders != 0 {
                add(&mut b, "TXT_KEY_TRAIT_WORLD_WONDER_PRODUCTION_MODIFIER", &[Arg::N(*global_wonders)]);
            }
            if *team_wonders != 0 {
                add(&mut b, "TXT_KEY_TRAIT_TEAM_WONDER_PRODUCTION_MODIFIER", &[Arg::N(*team_wonders)]);
            }
            if *national_wonders != 0 {
                add(&mut b, "TXT_KEY_TRAIT_NATIONAL_WONDER_PRODUCTION_MODIFIER", &[Arg::N(*national_wonders)]);
            }
        }
    }
    for y in 0..YieldType::NUM {
        if extra_yield_threshold[y] > 0 {
            add(
                &mut b,
                "TXT_KEY_TRAIT_EXTRA_YIELD_THRESHOLDS",
                &[Arg::S(YIELD_ICONS[y]), Arg::N(extra_yield_threshold[y]), Arg::S(YIELD_ICONS[y])],
            );
        }
        if trade_yield_modifier[y] != 0 {
            add(&mut b, "TXT_KEY_TRAIT_TRADE_YIELD_MODIFIERS", &[Arg::N(trade_yield_modifier[y]), Arg::S(YIELD_ICONS[y])]);
        }
    }
    for k in 0..CommerceType::NUM {
        if commerce_change[k] != 0 {
            add(&mut b, "TXT_KEY_TRAIT_COMMERCE_CHANGES", &[Arg::N(commerce_change[k]), Arg::S(COMMERCE_ICONS[k])]);
        }
        if commerce_modifier[k] != 0 {
            add(&mut b, "TXT_KEY_TRAIT_COMMERCE_MODIFIERS", &[Arg::N(commerce_modifier[k]), Arg::S(COMMERCE_ICONS[k])]);
        }
    }
    let promos: Vec<String> = d.promotions.keys().filter(|&p| free_promotion[p]).map(|p| display(d, p).into_owned()).collect();
    if !promos.is_empty() {
        add(&mut b, "TXT_KEY_TRAIT_FREE_PROMOTIONS", &[Arg::S(&promos.join(", "))]);
        for uc in d.unit_combats.keys().filter(|&uc| free_promotion_unit_combat[uc]) {
            b.push_str(&format!("{NEWLINE}[SPACE][SPACE][SPACE][SPACE][ICON_BULLET]{}", display(d, uc)));
        }
    }
    for o in d.civic_options.keys().filter(|&o| d.civic_options[o].trait_no_upkeep[t]) {
        add(&mut b, "TXT_KEY_TRAIT_NO_UPKEEP", &[Arg::S(&display(d, o))]);
    }
    // The units and buildings it builds faster, grouped by the speed-up.
    let speed = |n: i32| {
        if n == 100 {
            txt(d, "TXT_KEY_TRAIT_DOUBLE_SPEED", &[])
        } else {
            txt(d, "TXT_KEY_TRAIT_PRODUCTION_MODIFIER", &[Arg::N(n)])
        }
    };
    let mut last = 0;
    for su in d.special_units.keys() {
        let n = d.special_units[su].production_traits[t];
        if n != 0 {
            list_help(&mut b, &speed(n), &display(d, su), ", ", n != last);
            last = n;
        }
    }
    let mut last = 0;
    for class in d.unit_classes.keys().filter(|&c| !world_unit_class(d, c)) {
        let Some(u) = civ_unit(d, civ, class) else { continue };
        let n = d.units[u].production_traits[t];
        if n != 0 {
            list_help(&mut b, &speed(n), &display(d, u), ", ", n != last);
            last = n;
        }
    }
    let mut last = 0;
    for sb in d.special_buildings.keys() {
        let n = d.special_buildings[sb].production_traits[t];
        if n != 0 {
            list_help(&mut b, &speed(n), &display(d, sb), ", ", n != last);
            last = n;
        }
    }
    let mut last = 0;
    for class in d.building_classes.keys().filter(|&c| !world_wonder_class(d, c)) {
        let Some(bl) = civ_building(d, civ, class) else { continue };
        let n = d.buildings[bl].production_traits[t];
        if n != 0 {
            list_help(&mut b, &speed(n), &display(d, bl), ", ", n != last);
            last = n;
        }
    }
    let mut last = 0;
    for class in d.building_classes.keys().filter(|&c| !world_wonder_class(d, c)) {
        let Some(bl) = civ_building(d, civ, class) else { continue };
        let n = d.buildings[bl].happiness_traits[t];
        if n != 0 {
            let icon = if n > 0 { "[ICON_HAPPY]" } else { "[ICON_UNHAPPY]" };
            let start = txt(d, "TXT_KEY_TRAIT_BUILDING_HAPPINESS", &[Arg::N(n.abs()), Arg::S(icon)]);
            list_help(&mut b, &start, &display(d, bl), ", ", n != last);
            last = n;
        }
    }
    // FfH.
    for (has, key) in [
        (*adaptive, "TXT_KEY_TRAIT_ADAPTIVE_HELP"),
        (*agnostic, "TXT_KEY_TRAIT_AGNOSTIC_HELP"),
        (*assimilation, "TXT_KEY_TRAIT_ASSIMILATION_HELP"),
        (*barbarian_ally, "TXT_KEY_TRAIT_BARBARIAN_ALLY_HELP"),
        (*ignore_food, "TXT_KEY_TRAIT_IGNORE_FOOD_HELP"),
        (*insane, "TXT_KEY_TRAIT_INSANE_HELP"),
        (*sprawling, "TXT_KEY_TRAIT_SPRAWLING_HELP"),
    ] {
        if has {
            add(&mut b, key, &[]);
        }
    }
    if *max_cities != -1 {
        // C++ adds the world size's `getMaxCitiesMod`, unknown before the game: said in words.
        b.push_str(&txt(d, "TXT_KEY_TRAIT_MAX_CITIES_HELP", &[Arg::N(*max_cities)]));
        b.push_str(" (plus the world size's)");
    }
    for (n, key) in [
        (*free_xp_from_combat, "TXT_KEY_TRAIT_FREE_XP_FROM_COMBAT_HELP"),
        (*pillaging_gold, "TXT_KEY_TRAIT_PILLAGING_GOLD_HELP"),
        (*starting_gold, "TXT_KEY_TRAIT_STARTING_GOLD_HELP"),
        (*summon_duration, "TXT_KEY_TRAIT_SUMMON_DURATION_HELP"),
        (*upgrade_cost_modifier, "TXT_KEY_TRAIT_UPGRADE_COST_MODIFIER_HELP"),
    ] {
        if n != 0 {
            add(&mut b, key, &[Arg::N(n)]);
        }
    }
    // This game's (the Summoner trait: twice the summons).
    if *summon_multiplier > 1 {
        let times = if *summon_multiplier == 2 { "twice".to_string() } else { format!("{summon_multiplier} times") };
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Casters summon {times} as many units on the map. In battle each attack can command up to two bound summons."));
    }
    // This game's (docs/CARDS.md, the Condottieri Free State).
    if *unit_rush_gold > 0 {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Buys units at {unit_rush_gold} gold per hammer left, under any civic"));
    }
    finish(b)
}

/// What a leader brings (C++ `parseLeaderTraits` for the civilization picker): its alignment,
/// its civilization's hero and world spell, and each of the traits it starts with. In a game:
/// [`player_leader_help`].
pub fn leader_help(d: &GameData, l: LeaderHeadType, civ: Option<CivilizationType>) -> String {
    let info = &d.leader_heads[l];
    leader_lines(d, l, civ, info.alignment, &|t| info.has_trait[t], &|t| info.permanent_trait == Some(t))
}

/// [`leader_help`] of player `p`'s leader as it is now: its alignment and the traits it has
/// (`Player::traits`: the Adaptive choice, Insane, a card or an event change them). An Adaptive
/// leader's choice (`do_trait`) keeps its permanent trait, a card's and every trait that cannot be
/// chosen (its civilization's own). None without a leader.
pub fn player_leader_help(g: &Game, p: PlayerId) -> Option<String> {
    let l = g.player_get_leader_type(p)?;
    let pl = &g.players[p];
    let own = g.d.leader_heads[l].permanent_trait;
    let kept = |t: TraitType| {
        let info = &g.d.traits[t];
        own == Some(t) || pl.card_traits.contains(&t) || !(info.selectable || info.adaptive)
    };
    Some(leader_lines(g.d, l, g.player_get_civilization_type(p), pl.alignment, &|t| pl.traits[t], &kept))
}

/// Leader `l`'s help with `alignment` and the traits `has` names; those `permanent` names are
/// marked while the leader is Adaptive (nothing else replaces one trait and keeps another).
fn leader_lines(
    d: &GameData,
    l: LeaderHeadType,
    civ: Option<CivilizationType>,
    alignment: Option<AlignmentType>,
    has: &dyn Fn(TraitType) -> bool,
    permanent: &dyn Fn(TraitType) -> bool,
) -> String {
    let info = &d.leader_heads[l];
    let mut b = format!("[COLOR_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", display(d, l));
    if let Some(a) = alignment {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_ALIGNMENT", &[Arg::S(&display(d, a))]));
    }
    // The Sundering's minor leaders (`minor_leader_of`, docs/CARDS.md section 4).
    if let Some(c) = info.minor_leader_of {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_MINOR_LEADER_OF", &[Arg::S(&display(d, c))]));
    }
    let civ = civ.or(info.minor_leader_of);
    if let Some(c) = civ {
        if let Some(hero) = d.civilizations[c].hero {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_HERO", &[Arg::S(&display(d, hero))]));
        }
        for s in d.spells.keys().filter(|&s| d.spells[s].global && d.spells[s].civilization_prereq == Some(c)) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_GLOBAL_SPELL", &[Arg::S(&display(d, s))]));
        }
    }
    let adaptive = d.traits.keys().any(|t| has(t) && d.traits[t].adaptive);
    for t in d.traits.keys().filter(|&t| has(t)) {
        b.push_str(NEWLINE);
        b.push_str(&trait_lines(d, t, civ, adaptive && permanent(t)));
    }
    b
}

/// What a civilization brings (C++ `parseCivInfos` for the civilization picker): its starting
/// techs, trait, hero, world spell, terrain yields, unique and blocked units and buildings, and
/// its special abilities (its XML help).
pub fn civ_help(d: &GameData, c: CivilizationType) -> String {
    let info = &d.civilizations[c];
    let head = |b: &mut String, key: &str| {
        b.push_str(NEWLINE);
        b.push_str(&format!("[COLOR_ALT_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", txt(d, key, &[])));
    };
    let item = |b: &mut String, s: &str| b.push_str(&format!("{NEWLINE}[SPACE][SPACE][ICON_BULLET]{s}"));
    let none = |b: &mut String, key: &str| b.push_str(&format!("{NEWLINE}[SPACE][SPACE]{}", txt(d, key, &[])));
    let mut b = format!("[COLOR_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", display(d, c));

    head(&mut b, "TXT_KEY_FREE_TECHS");
    let techs: Vec<TechType> = d.techs.keys().filter(|&t| info.civilization_free_techs[t]).collect();
    for &t in &techs {
        item(&mut b, &display(d, t));
    }
    if techs.is_empty() {
        none(&mut b, "TXT_KEY_FREE_TECHS_NO");
    }
    if let Some(t) = info.civ_trait {
        head(&mut b, "TXT_KEY_CIV_TRAIT");
        item(&mut b, &display(d, t));
    }
    if let Some(hero) = info.hero {
        head(&mut b, "TXT_KEY_HERO_PEDIA");
        item(&mut b, &display(d, hero));
    }
    // This game's (docs/CARDS.md, "New civilizations").
    if let Some(p) = info.unit_promotion {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Its land units start with the [LINK=literal]{}[\\LINK] promotion", display(d, p)));
    }
    // This game's (docs/CARDS.md, Wake the Hill Clans).
    for y in 0..YieldType::NUM {
        let n = info.hills_yield_change[y];
        if n != 0 {
            b.push_str(&format!("{NEWLINE}[ICON_BULLET]{n:+}{} on each of its plots on hills", YIELD_ICONS[y]));
        }
    }
    head(&mut b, "TXT_KEY_GLOBAL_SPELL_PEDIA");
    // This game's world rituals (docs/CARDS.md): the ritual whose charge the spell spends, with its
    // base cost (before the game speed and each completion's doubling); a ritual no spell spends.
    let rituals: Vec<ProjectType> = d.projects.keys().filter(|&p| d.projects[p].world_ritual && d.projects[p].prereq_civilization == Some(c)).collect();
    for s in d.spells.keys().filter(|&s| d.spells[s].global && d.spells[s].civilization_prereq == Some(c)) {
        match d.spells[s].ritual_charge.filter(|r| rituals.contains(r)) {
            Some(r) => item(&mut b, &format!("{} (charge: {}, base cost {})", display(d, s), display(d, r), d.projects[r].production_cost)),
            None => item(&mut b, &display(d, s)),
        }
    }
    for &r in rituals.iter().filter(|&&r| !d.spells.keys().any(|s| d.spells[s].ritual_charge == Some(r))) {
        item(&mut b, &format!("{} (acts at completion, base cost {})", display(d, r), d.projects[r].production_cost));
    }
    let mut first = true;
    for terrain in d.terrains.keys().filter(|&t| d.terrains[t].civilization_yield_type == Some(c)) {
        for y in 0..YieldType::NUM {
            let n = d.terrains[terrain].civilization_yield_change[y];
            if n != 0 {
                if first {
                    head(&mut b, "TXT_KEY_MISC_CIV_TERRAIN");
                    first = false;
                }
                item(&mut b, &txt(d, "TXT_KEY_MISC_CIV_TERRAIN_MOD", &[Arg::N(n), Arg::S(YIELD_ICONS[y]), Arg::S(&display(d, terrain))]));
            }
        }
    }
    // Unique units: the civilization's own in place of a class default ("Ours - (Default)"), or
    // a unit only it can build.
    head(&mut b, "TXT_KEY_FREE_UNITS");
    let mut found = false;
    for class in d.unit_classes.keys() {
        let (Some(ours), Some(default)) = (civ_unit(d, Some(c), class), d.unit_classes[class].default_unit_index) else { continue };
        if ours != default {
            item(&mut b, &format!("{} - ({})", display(d, ours), display(d, default)));
            found = true;
        } else if !world_unit_class(d, class) && d.units[default].prereq_civ == Some(c) {
            item(&mut b, &display(d, ours));
            found = true;
        }
    }
    if !found {
        none(&mut b, "TXT_KEY_FREE_UNITS_NO");
    }
    head(&mut b, "TXT_KEY_MISC_CIV_BLOCKED_UNITS");
    let mut found = false;
    for class in d.unit_classes.keys() {
        let default = d.unit_classes[class].default_unit_index;
        if let Some(def) = default.filter(|&u| civ_unit(d, Some(c), class).is_none() && !world_unit_class(d, class) && d.units[u].prereq_civ.is_none()) {
            item(&mut b, &display(d, def));
            found = true;
        }
    }
    if !found {
        none(&mut b, "TXT_KEY_MISC_CIV_BLOCKED_UNITS_NO");
    }
    head(&mut b, "TXT_KEY_UNIQUE_BUILDINGS");
    let mut found = false;
    for class in d.building_classes.keys() {
        let Some(ours) = civ_building(d, Some(c), class) else { continue };
        let default = d.building_classes[class].default_building_index;
        if (default.is_some() || d.buildings[ours].prereq_civ == Some(c)) && Some(ours) != default {
            match default.filter(|_| d.buildings[ours].prereq_civ != Some(c)) {
                Some(def) => item(&mut b, &format!("{} - ({})", display(d, ours), display(d, def))),
                None => item(&mut b, &display(d, ours)),
            }
            found = true;
        }
    }
    if !found {
        none(&mut b, "TXT_KEY_UNIQUE_BUILDINGS_NO");
    }
    head(&mut b, "TXT_KEY_MISC_CIV_BLOCKED_BUILDINGS");
    let mut found = false;
    for class in d.building_classes.keys() {
        if let Some(def) = d.building_classes[class].default_building_index.filter(|_| civ_building(d, Some(c), class).is_none()) {
            item(&mut b, &display(d, def));
            found = true;
        }
    }
    if !found {
        none(&mut b, "TXT_KEY_MISC_CIV_BLOCKED_BUILDINGS_NO");
    }
    let help = crate::names::text(d, &info.base.help);
    if !info.base.help.is_empty() && help != info.base.help {
        head(&mut b, "TXT_KEY_MISC_CIV_SPECIAL_ABILITIES");
        item(&mut b, help);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traits_leaders_and_civilizations_say_what_they_bring() {
        let d = ffh_data::global();
        let bannor = d.t::<CivilizationType>("CIVILIZATION_BANNOR");
        let civ = civ_help(d, bannor);
        for part in ["Starting Technologies", "Civilization Trait", "Hero", "World Spell", "Unique Units", "Unique Buildings", "Crusade"] {
            assert!(civ.contains(part), "{part}: {civ}");
        }
        // Every trait a playable leader has says more than its name.
        for l in d.leader_heads.keys() {
            for t in d.traits.keys().filter(|&t| d.leader_heads[l].has_trait[t]) {
                let h = trait_help(d, t, None);
                assert!(h.matches("[ICON_BULLET]").count() >= 1, "{}: {h}", crate::names::name(d, t));
            }
        }
        let fin = trait_help(d, d.t::<TraitType>("TRAIT_FINANCIAL"), None);
        assert!(fin.contains("[ICON_BULLET]"), "{fin}");
        assert!(!civ.contains("%s") && !civ.contains("%d") && !fin.contains("%D"), "{civ}{fin}");
    }

    /// An Adaptive leader's help marks the trait its choices never replace, and no other leader's
    /// does (the audit's F394); the trait says when the choice comes and what it replaces.
    #[test]
    fn an_adaptive_leader_marks_its_permanent_trait() {
        let d = ffh_data::global();
        let marked = |t: &str| format!("[COLOR_ALT_HIGHLIGHT_TEXT]{}[COLOR_REVERT]{}", display(d, d.t::<TraitType>(t)), txt(d, "TXT_KEY_TRAIT_PERMANENT", &[]));
        let help = leader_help(d, d.t::<LeaderHeadType>("LEADER_CARDITH"), None);
        assert!(help.contains(&marked("TRAIT_EXPANSIVE")), "{help}");
        assert!(!help.contains(&marked("TRAIT_PHILOSOPHICAL")), "{help}");
        assert!(help.contains("Turn 95 and every 100 turns after"), "{help}");
        for l in d.leader_heads.keys().filter(|&l| !d.leader_heads[l].has_trait[d.t::<TraitType>("TRAIT_ADAPTIVE")]) {
            assert!(!leader_help(d, l, None).contains("(permanent)"), "{}", crate::names::name(d, l));
        }
    }

    /// In a game an Adaptive leader's help also marks its civilization's trait and a card's, which
    /// the choice keeps, so that the one trait left unmarked is the one it replaces (F394).
    #[test]
    fn an_adaptive_leader_in_a_game_marks_every_trait_it_keeps() {
        let d = ffh_data::global();
        let t = |n: &str| d.t::<TraitType>(n);
        let mut setup = ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
        setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_KURIOTATES"));
        setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_CARDITH"));
        let mut g = Game::new(d, setup);
        g.game_init();
        let p = PlayerId(0);
        g.player_set_has_trait(p, t("TRAIT_FINANCIAL"), true);
        g.players[p].card_traits.push(t("TRAIT_FINANCIAL"));
        let help = player_leader_help(&g, p).unwrap();
        let mark = txt(d, "TXT_KEY_TRAIT_PERMANENT", &[]);
        let head = |n: &str| format!("[COLOR_ALT_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", display(d, t(n)));
        for (name, kept) in [("TRAIT_EXPANSIVE", true), ("TRAIT_SPRAWLING", true), ("TRAIT_FINANCIAL", true), ("TRAIT_PHILOSOPHICAL", false), ("TRAIT_ADAPTIVE", false)] {
            assert!(help.contains(&head(name)), "{name}: {help}");
            assert_eq!(help.contains(&format!("{}{mark}", head(name))), kept, "{name}: {help}");
        }
    }

    /// The Barbarian trait says when its peace ends (the audit's F395).
    #[test]
    fn the_barbarian_trait_says_when_its_peace_ends() {
        let d = ffh_data::global();
        let help = trait_help(d, d.t::<TraitType>("TRAIT_BARBARIAN"), None);
        assert!(help.contains("From turn 20") && help.contains("1.5 times the score of the second-ranked player"), "{help}");
    }

    /// The World Spell part names the ritual whose charge the spell spends, with its base cost.
    #[test]
    fn the_world_spell_names_its_ritual() {
        let d = ffh_data::global();
        let civ = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_HIPPUS"));
        assert!(civ.contains("[ICON_BULLET]Warcry (charge: Ritual: Warcry, base cost 100)"), "{civ}");
    }

    /// The Falling of the Wings' Scorched Host (docs/CARDS.md): its help shows its rules.
    #[test]
    fn the_scorched_host_says_what_it_brings() {
        let d = ffh_data::global();
        let host = d.t::<CivilizationType>("CIVILIZATION_SCORCHED_HOST");
        let civ = civ_help(d, host);
        for part in ["Bhall's Brand", "Cinder Angel", "Ashen Seraph", "Pyre", "Flames", "Sariel"] {
            assert!(civ.contains(part), "{part}: {civ}");
        }
        let leader = leader_help(d, d.t::<LeaderHeadType>("LEADER_SARIEL"), Some(host));
        for part in ["Iconoclast", "Charismatic", "Evil"] {
            assert!(leader.contains(part), "{part}: {leader}");
        }
    }
}
