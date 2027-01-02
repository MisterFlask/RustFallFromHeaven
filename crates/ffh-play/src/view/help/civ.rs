//! What a civilization, a leader and a trait bring (the new-game screen's help): C++
//! `CvGameTextMgr::parseCivInfos`, `parseLeaderTraits` and `parseTraits`, as the civilization
//! picker shows them (not the Dawn of Man screen's short form).

use ffh_core::game::Game;
use ffh_core::ids::PlayerId;
use ffh_data::*;

use super::{finish, grouped_help, list_help, txt, Arg, COMMERCE_ICONS, NEWLINE, YIELD_ICONS};
use crate::names::{display, or_list};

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
    trait_lines(d, t, civ, false, false)
}

/// [`trait_help`], its name marked `(permanent)` when `permanent` (an Adaptive leader's trait that
/// the choice of a new one does not replace), and without what it gives at the start of the game when
/// `joins_late` (a leader who only enters during a game is never paid it: `player_init_free_state`).
fn trait_lines(d: &GameData, t: TraitType, civ: Option<CivilizationType>, permanent: bool, joins_late: bool) -> String {
    let TraitInfo {
        base,
        short_description: _,
        health,
        happiness,
        max_anarchy,
        maintenance_modifier,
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
        mutates_units,
        seal_happiness,
        faith_happiness,
        // Whether the Adaptive trait may pick it: not what the trait does.
        selectable: _,
        sprawling,
        free_xp_from_combat,
        max_cities,
        raid_gold_modifier,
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
        gold_from_kill,
        raid_war_squads,
        city_perk_level_change,
        capital_golden_age_civilizations,
        mana_tile_commerce,
        starting_unit_class,
        first_city_specialists,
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
    if *maintenance_modifier != 0 {
        add(&mut b, "TXT_KEY_TRAIT_MAINTENANCE_MODIFIER", &[Arg::N(*maintenance_modifier)]);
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
    // (A trait for every unit combat names none.)
    if !promos.is_empty() && d.unit_combats.keys().all(|uc| free_promotion_unit_combat[uc]) {
        add(&mut b, "TXT_KEY_TRAIT_FREE_PROMOTIONS_ALL", &[Arg::S(&promos.join(", "))]);
    } else if !promos.is_empty() {
        add(&mut b, "TXT_KEY_TRAIT_FREE_PROMOTIONS", &[Arg::S(&promos.join(", "))]);
        for uc in d.unit_combats.keys().filter(|&uc| free_promotion_unit_combat[uc]) {
            b.push_str(&format!("{NEWLINE}[SPACE][SPACE][SPACE][SPACE][ICON_BULLET]{}", display(d, uc)));
        }
    }
    // The units and buildings it builds faster, grouped by the speed-up.
    let speed = |n: i32| {
        if n == 100 {
            txt(d, "TXT_KEY_TRAIT_DOUBLE_SPEED", &[])
        } else {
            txt(d, "TXT_KEY_TRAIT_PRODUCTION_MODIFIER", &[Arg::N(n)])
        }
    };
    grouped_help(&mut b, &speed, d.special_units.keys().map(|su| (d.special_units[su].production_traits[t], display(d, su).into_owned())));
    let units = d.unit_classes.keys().filter(|&c| !world_unit_class(d, c)).filter_map(|c| civ_unit(d, civ, c));
    grouped_help(&mut b, &speed, units.map(|u| (d.units[u].production_traits[t], display(d, u).into_owned())));
    grouped_help(&mut b, &speed, d.special_buildings.keys().map(|sb| (d.special_buildings[sb].production_traits[t], display(d, sb).into_owned())));
    let buildings: Vec<BuildingType> = d.building_classes.keys().filter(|&c| !world_wonder_class(d, c)).filter_map(|c| civ_building(d, civ, c)).collect();
    grouped_help(&mut b, &speed, buildings.iter().map(|&bl| (d.buildings[bl].production_traits[t], display(d, bl).into_owned())));
    let happy = |n: i32| {
        let icon = if n > 0 { "[ICON_HAPPY]" } else { "[ICON_UNHAPPY]" };
        txt(d, "TXT_KEY_TRAIT_BUILDING_HAPPINESS", &[Arg::N(n.abs()), Arg::S(icon)])
    };
    grouped_help(&mut b, &happy, buildings.iter().map(|&bl| (d.buildings[bl].happiness_traits[t], display(d, bl).into_owned())));
    // The buildings only its cities can build (the Command Post).
    let own: Vec<String> =
        d.building_classes.keys().filter_map(|c| civ_building(d, civ, c)).filter(|&bl| d.buildings[bl].prereq_trait == Some(t)).map(|bl| display(d, bl).into_owned()).collect();
    list_help(&mut b, &txt(d, "TXT_KEY_TRAIT_CAN_BUILD", &[]), &own);
    // FfH.
    for (has, key) in [
        (*adaptive, "TXT_KEY_TRAIT_ADAPTIVE_HELP"),
        (*agnostic, "TXT_KEY_TRAIT_AGNOSTIC_HELP"),
        // `py_cannot_research` asks for the trait by name: not Iconoclast's, which is agnostic too.
        (d.ty::<TraitType>("TRAIT_AGNOSTIC") == Some(t), "TXT_KEY_TRAIT_AGNOSTIC_TECHS_HELP"),
        (*assimilation, "TXT_KEY_TRAIT_ASSIMILATION_HELP"),
        (*barbarian_ally, "TXT_KEY_TRAIT_BARBARIAN_ALLY_HELP"),
        (*ignore_food, "TXT_KEY_TRAIT_IGNORE_FOOD_HELP"),
        (*insane, "TXT_KEY_TRAIT_INSANE_HELP"),
        (*mutates_units, "TXT_KEY_TRAIT_MUTATES_UNITS_HELP"),
        (*sprawling, "TXT_KEY_TRAIT_SPRAWLING_HELP"),
    ] {
        if has {
            add(&mut b, key, &[]);
        }
    }
    for (r, &n) in faith_happiness.iter_enumerated().filter(|&(_, &n)| n != 0) {
        add(&mut b, "TXT_KEY_TRAIT_FAITH_HAPPINESS", &[Arg::N(n), Arg::S(&display(d, r))]);
    }
    if *max_cities != -1 {
        // C++ adds the world size's `getMaxCitiesMod`, unknown before the game: said in words.
        b.push_str(&txt(d, "TXT_KEY_TRAIT_MAX_CITIES_HELP", &[Arg::N(*max_cities)]));
        b.push_str(" (plus the world size's)");
    }
    for (n, key) in [
        (*free_xp_from_combat, "TXT_KEY_TRAIT_FREE_XP_FROM_COMBAT_HELP"),
        (*seal_happiness, "TXT_KEY_TRAIT_SEAL_HAPPINESS_HELP"),
        (*raid_gold_modifier, "TXT_KEY_TRAIT_RAID_GOLD_HELP"),
        (if joins_late { 0 } else { *starting_gold }, "TXT_KEY_TRAIT_STARTING_GOLD_HELP"),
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
    if *gold_from_kill > 0 {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]+{gold_from_kill} gold for each enemy unit killed, except animals"));
    }
    if *raid_war_squads > 0 {
        let base = d.defines.raid_war_squads;
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Raid wars allow {} squads on enemy land instead of {base}", base + raid_war_squads));
    }
    if *city_perk_level_change != 0 {
        let base = ffh_core::city::specialties::PERK_CULTURE_LEVEL;
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Cities choose their city perk at culture level {} instead of {base}", (base + city_perk_level_change).max(1)));
    }
    if let Some(unit) = starting_unit_class.filter(|_| !joins_late).and_then(|c| civ_unit(d, civ, c)) {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Starts the game with 1 {}", display(d, unit)));
    }
    if *first_city_specialists > 0 {
        let what = if *first_city_specialists == 1 { "a free specialist of a random type".to_string() } else { format!("{first_city_specialists} free specialists of random types") };
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]The first city founded has {what}"));
    }
    if *mana_tile_commerce != 0 {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]{mana_tile_commerce:+} [ICON_COMMERCE] on tiles with mana"));
    }
    let capitals: Vec<String> = capital_golden_age_civilizations.keys().filter(|&c| capital_golden_age_civilizations[c]).map(|c| d.text.name(&d.civilizations[c].adjective_key).to_string()).collect();
    if !capitals.is_empty() {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Capturing the {} capital starts a Golden Age (once per civilization)", or_list(&capitals)));
    }
    finish(b)
}

/// What a leader brings (C++ `parseLeaderTraits` for the civilization picker): its alignment,
/// or the ones its player may choose ([`alignment_choice`]), its civilization's hero and world spell,
/// and each of the traits it starts with. In a game: [`player_leader_help`].
pub fn leader_help(d: &GameData, l: LeaderHeadType, civ: Option<CivilizationType>) -> String {
    let info = &d.leader_heads[l];
    let alignment = alignment_choice(d, l).or_else(|| info.alignment.map(|a| display(d, a).into_owned()));
    leader_lines(d, l, civ, alignment, &|t| info.has_trait[t], &|t| info.permanent_trait == Some(t))
}

/// The alignments leader `l`'s player chooses from at the start of the game (Decius): the options
/// of a trigger that always fires (weight -1) for this leader alone and sets the alignment. None
/// for a leader whose alignment is fixed.
fn alignment_choice(d: &GameData, l: LeaderHeadType) -> Option<String> {
    let trigger = d.event_triggers.iter().find(|t| {
        t.probability == -1
            && t.prereq_leader == Some(l)
            && !t.events.is_empty()
            && t.events.iter().all(|&e| d.events[e].python_callback.starts_with("doPickAlignment"))
    })?;
    let names: Vec<String> = trigger.events.iter().map(|&e| display(d, e).into_owned()).collect();
    Some(format!("{} (chosen at the start of the game)", or_list(&names)))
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
    let alignment = pl.alignment.map(|a| display(g.d, a).into_owned());
    let mut help = leader_lines(g.d, l, g.player_get_civilization_type(p), alignment, &|t| pl.traits[t], &kept);
    let claimed: Vec<String> = pl.capitals_claimed.0.iter().map(|&c| g.d.text.name(&g.d.civilizations[c].short_description_key).to_string()).collect();
    if !claimed.is_empty() {
        help.push_str(&format!("{NEWLINE}Golden Ages gained from capitals: {}", claimed.join(", ")));
    }
    let happy = g.player_seal_happiness(p);
    if happy > 0 {
        help.push_str(&format!("{NEWLINE}Seals restored with the Order: {} ({happy:+}[ICON_HAPPY]/City)", g.player_prophecies(p)));
    }
    Some(help)
}

/// `help` ([`trait_help`], [`leader_help`], [`civ_help`]) without the name it begins with, for a
/// tooltip whose title is that name.
pub fn without_name(help: String, name: &str) -> String {
    for color in ["COLOR_HIGHLIGHT_TEXT", "COLOR_ALT_HIGHLIGHT_TEXT"] {
        if let Some(rest) = help.strip_prefix(&format!("[{color}]{name}[COLOR_REVERT]")) {
            return finish(rest.to_string());
        }
    }
    help
}

/// Whether leader `l` can only enter during a game: a minor leader, or one no playable civilization
/// lists (Basium, the leaders of the cards' civilizations).
fn joins_late(d: &GameData, l: LeaderHeadType) -> bool {
    let info = &d.leader_heads[l];
    info.preferred_breakaway || info.minor_leader_of.is_some() || !d.civilizations.iter().any(|c| c.playable && c.leaders[l])
}

/// Civilization `c`'s world rituals, each with the world spell that spends its charge (none for a
/// ritual that acts at its completion). Every world spell has such a ritual.
fn world_rituals(d: &GameData, c: CivilizationType) -> Vec<(ProjectType, Option<SpellType>)> {
    d.projects
        .keys()
        .filter(|&r| d.projects[r].world_ritual && d.projects[r].prereq_civilization == Some(c))
        .map(|r| (r, d.spells.keys().find(|&s| d.spells[s].global && d.spells[s].ritual_charge == Some(r))))
        .collect()
}

/// The religions leader `l` refuses as state religion (`player_religion_refusal`: a weight of -100
/// or less, humans too), as a line. None for a leader without such a bar and for an Agnostic one,
/// whose trait says it.
fn religion_bar(d: &GameData, l: LeaderHeadType, civ: Option<CivilizationType>, has: &dyn Fn(TraitType) -> bool) -> Option<String> {
    let of_civ = civ.and_then(|c| d.civilizations[c].civ_trait);
    if d.traits.keys().any(|t| d.traits[t].agnostic && (has(t) || of_civ == Some(t))) {
        return None;
    }
    let (barred, open): (Vec<ReligionType>, Vec<ReligionType>) =
        d.religions.keys().partition(|&r| d.leader_heads[l].religion_weight_modifier[r] <= -100);
    let names: Vec<String> = barred.iter().map(|&r| format!("the {}", display(d, r))).collect();
    if names.is_empty() {
        return None;
    }
    Some(match open[..] {
        [] => "[ICON_BULLET]Cannot adopt a state religion".to_string(),
        [only] => format!("[ICON_BULLET]Can adopt only the {} as state religion", display(d, only)),
        _ => format!("[ICON_BULLET]Cannot adopt {} as state religion", or_list(&names)),
    })
}

/// What a civilization that only enters during a game knows as it arrives; its row's free techs
/// are given at the start of a game alone. Empty for one a game can start with, and for the
/// barbarians.
fn late_techs(d: &GameData, c: CivilizationType) -> Vec<String> {
    let is = |name: &str| d.ty::<CivilizationType>(name) == Some(c);
    if d.civilizations[c].playable || is("CIVILIZATION_BARBARIAN") {
        Vec::new()
    } else if is("CIVILIZATION_INFERNAL") {
        // `infernals_new_player`.
        vec![
            "The technologies (except cards) that at least half of the teams know, and again when Armageddon begins".to_string(),
            display(d, d.t::<TechType>("TECH_GUILDS")).into_owned(),
            display(d, d.t::<TechType>("TECH_SAILING")).into_owned(),
        ]
    } else if is("CIVILIZATION_MERCURIANS") {
        // `ev_mercurian_gate`.
        vec!["The technologies of the team they join".to_string()]
    } else {
        // The cards' civilizations (`cards::world::birth`).
        let mut out = vec!["The technologies (except cards) of the civilization it comes from, or without one, those at least half of the teams know".to_string()];
        // (`Birth::techs`: what its first units need.)
        let extra = ffh_core::ffh::cards::armageddon_civs::starting_techs(d, c);
        out.extend(extra.into_iter().map(|t| format!("{} and the technologies leading to it", display(d, t))));
        out
    }
}

/// Leader `l`'s help with `alignment` and the traits `has` names; those `permanent` names are
/// marked while the leader is Adaptive (nothing else replaces one trait and keeps another).
fn leader_lines(
    d: &GameData,
    l: LeaderHeadType,
    civ: Option<CivilizationType>,
    alignment: Option<String>,
    has: &dyn Fn(TraitType) -> bool,
    permanent: &dyn Fn(TraitType) -> bool,
) -> String {
    let info = &d.leader_heads[l];
    let mut b = format!("[COLOR_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", display(d, l));
    if let Some(a) = alignment {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_ALIGNMENT", &[Arg::S(&a)]));
    }
    // The minor leaders of breakaway factions and vassals (`minor_leader_of`, docs/CARDS.md section 4).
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
        for (ritual, spell) in world_rituals(d, c) {
            let name = spell.map_or_else(|| display(d, ritual), |s| display(d, s));
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_GLOBAL_SPELL", &[Arg::S(&name)]));
        }
    }
    if let Some(bar) = religion_bar(d, l, civ, has) {
        b.push_str(NEWLINE);
        b.push_str(&bar);
    }
    let late = joins_late(d, l);
    let adaptive = d.traits.keys().any(|t| has(t) && d.traits[t].adaptive);
    for t in d.traits.keys().filter(|&t| has(t)) {
        b.push_str(NEWLINE);
        b.push_str(&trait_lines(d, t, civ, adaptive && permanent(t), late));
    }
    b
}

/// The mechanical effects of promotion `p` as trimmed phrases, without bullet icons.
fn promo_effects(d: &GameData, p: PromotionType) -> Vec<String> {
    super::promotion::effects(d, p)
        .replace("[ICON_BULLET]", "")
        .split(NEWLINE)
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// What civilization trait `t` does mechanically, as clean lines for `civ_help` (inlining any
/// free promotion's effects so the player sees what Dexterous, Horselord, Sinister, Sundered, and
/// Bodyguard actually grant).
fn civ_trait_effects(d: &GameData, t: TraitType, c: CivilizationType) -> Vec<String> {
    let info = &d.traits[t];
    let mut out = Vec::new();
    let promos: Vec<PromotionType> = d.promotions.keys().filter(|&p| info.free_promotion[p]).collect();
    if !promos.is_empty() {
        let combats: Vec<String> = d.unit_combats.keys().filter(|&uc| info.free_promotion_unit_combat[uc]).map(|uc| display(d, uc).into_owned()).collect();
        let who = if combats.is_empty() { "Units".to_string() } else { crate::names::and_list(&combats) };
        for p in promos {
            let fx = promo_effects(d, p);
            let link = format!("[LINK={}]{}[\\LINK]", crate::names::name(d, p), display(d, p));
            if fx.is_empty() {
                out.push(format!("{who} start with {link}"));
            } else {
                out.push(format!("{who} start with {link} ({})", fx.join(", ")));
            }
        }
    }
    // Any other effects from `trait_lines` (Agnostic, Sprawling, Fallow, etc.), skipping the name
    // line and the raw Free Promotions block already expanded above.
    let raw = without_name(trait_lines(d, t, Some(c), false, false), &display(d, t));
    let mut skip_combats = false;
    for l in raw.split(NEWLINE) {
        let trimmed = l.trim_start_matches("[SPACE]").trim();
        let body = trimmed.strip_prefix("[ICON_BULLET]").unwrap_or(trimmed).trim();
        if body.is_empty() {
            continue;
        }
        if body.starts_with("Free Promotion (") || body.starts_with("Free Promotions (") {
            skip_combats = true;
            continue;
        }
        if skip_combats && l.starts_with("[SPACE][SPACE][SPACE][SPACE][ICON_BULLET]") {
            continue;
        }
        skip_combats = false;
        out.push(body.to_string());
    }
    out
}

/// Palace starting resources/mana and empire-wide bonuses for civilization `c`.
fn palace_lines(d: &GameData, c: CivilizationType) -> Vec<String> {
    let Some(palace_class) = d.ty::<BuildingClassType>("BUILDINGCLASS_PALACE") else {
        return Vec::new();
    };
    let Some(palace) = civ_building(d, Some(c), palace_class) else {
        return Vec::new();
    };
    let p = &d.buildings[palace];
    let mut out = Vec::new();
    let mut bonuses = Vec::new();
    for b in [p.free_bonus, p.free_bonus2, p.free_bonus3].into_iter().flatten() {
        if !bonuses.contains(&b) {
            bonuses.push(b);
        }
    }
    if !bonuses.is_empty() {
        let names: Vec<String> = bonuses.iter().map(|&b| format!("[LINK={}]{}[\\LINK]", crate::names::name(d, b), display(d, b))).collect();
        out.push(format!("Starting resources: {}", names.join(", ")));
    }
    for y in 0..YieldType::NUM {
        let n = p.global_sea_plot_yield_change[y];
        if n != 0 {
            out.push(format!("{n:+}{} on all water tiles", YIELD_ICONS[y]));
        }
    }
    if p.all_city_defense_modifier != 0 {
        out.push(format!("{:+}% Defense in all cities", p.all_city_defense_modifier));
    }
    if p.global_health != 0 {
        let icon = if p.global_health > 0 { "[ICON_HEALTHY]" } else { "[ICON_UNHEALTHY]" };
        out.push(format!("{:+} {icon} in all cities", p.global_health));
    }
    if p.global_war_weariness_modifier != 0 {
        out.push(format!("{:+}% War Weariness", p.global_war_weariness_modifier));
    }
    if p.great_people_rate_change != 0 {
        let kind = p.great_people_unit_class.map(|uc| format!(" ({})", display(d, uc))).unwrap_or_default();
        out.push(format!("{:+}[ICON_GREATPEOPLE]{kind} per turn in the capital", p.great_people_rate_change));
    }
    if p.great_people_rate_modifier != 0 {
        out.push(format!("{:+}% [ICON_GREATPEOPLE] rate in the capital", p.great_people_rate_modifier));
    }
    if p.military_production_modifier != 0 {
        out.push(format!("{:+}% military unit production in the capital", p.military_production_modifier));
    }
    out
}

/// Mechanical effect lines of a civilization's world ritual (from its spell's help if one spends
/// its charge, else from the ritual's own help).
fn world_ritual_effect_lines(d: &GameData, r: ProjectType, spell: Option<SpellType>) -> Vec<String> {
    let raw = spell
        .and_then(|s| {
            let key = &d.spells[s].base.help;
            let text = crate::names::text(d, key);
            (!key.is_empty() && text != key).then_some(text)
        })
        .or_else(|| {
            let key = &d.projects[r].base.help;
            let text = crate::names::text(d, key);
            (!key.is_empty() && text != key).then_some(text)
        });
    let Some(raw) = raw else { return Vec::new() };
    raw.split(NEWLINE)
        .map(|l| {
            let l = l.trim_start_matches("[SPACE]").trim();
            l.strip_prefix("[ICON_BULLET]").unwrap_or(l).trim().to_string()
        })
        .filter(|l| !l.is_empty())
        .collect()
}

/// What a civilization brings (C++ `parseCivInfos` for the civilization picker): its starting
/// techs, trait (with effects), default race (with effects), palace starting resources and empire
/// bonuses, hero, world spell (with effects), terrain yields, unique and blocked units and
/// buildings, and its special abilities (auto-generated rules and XML help).
pub fn civ_help(d: &GameData, c: CivilizationType) -> String {
    let info = &d.civilizations[c];
    let head = |b: &mut String, key: &str| {
        b.push_str(NEWLINE);
        b.push_str(&format!("[COLOR_ALT_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", txt(d, key, &[])));
    };
    let head_label = |b: &mut String, label: &str| {
        b.push_str(NEWLINE);
        b.push_str(&format!("[COLOR_ALT_HIGHLIGHT_TEXT]{label}[COLOR_REVERT]"));
    };
    let item = |b: &mut String, s: &str| b.push_str(&format!("{NEWLINE}[SPACE][SPACE][ICON_BULLET]{s}"));
    let sub_item = |b: &mut String, s: &str| b.push_str(&format!("{NEWLINE}[SPACE][SPACE][SPACE][SPACE][ICON_BULLET]{s}"));
    let none = |b: &mut String, key: &str| b.push_str(&format!("{NEWLINE}[SPACE][SPACE]{}", txt(d, key, &[])));
    let mut b = format!("[COLOR_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", display(d, c));

    head(&mut b, "TXT_KEY_FREE_TECHS");
    let mut techs: Vec<String> = d.techs.keys().filter(|&t| info.civilization_free_techs[t]).map(|t| display(d, t).into_owned()).collect();
    techs.extend(late_techs(d, c));
    for t in &techs {
        item(&mut b, t);
    }
    if techs.is_empty() {
        none(&mut b, "TXT_KEY_FREE_TECHS_NO");
    }
    if let Some(t) = info.civ_trait {
        head(&mut b, "TXT_KEY_CIV_TRAIT");
        item(&mut b, &display(d, t));
        for line in civ_trait_effects(d, t, c) {
            sub_item(&mut b, &line);
        }
    }
    if let Some(race) = info.default_race {
        head_label(&mut b, "Default Race");
        let fx: Vec<String> = promo_effects(d, race).into_iter().filter(|l| !l.starts_with("Race:")).collect();
        let link = format!("[LINK={}]{}[\\LINK]", crate::names::name(d, race), display(d, race));
        if fx.is_empty() {
            item(&mut b, &link);
        } else {
            item(&mut b, &format!("{link}: {}", fx.join(", ")));
        }
    }
    let palace = palace_lines(d, c);
    if !palace.is_empty() {
        head_label(&mut b, "Palace");
        for line in palace {
            item(&mut b, &line);
        }
    }
    if let Some(hero) = info.hero {
        head(&mut b, "TXT_KEY_HERO_PEDIA");
        item(&mut b, &display(d, hero));
    }
    let rituals = world_rituals(d, c);
    if !rituals.is_empty() {
        head(&mut b, "TXT_KEY_GLOBAL_SPELL_PEDIA");
    }
    // This game's world rituals (docs/CARDS.md): the ritual whose charge the spell spends, with its
    // base cost (before the game speed and each completion's doubling); a ritual no spell spends.
    for (r, spell) in rituals {
        let cost = d.projects[r].production_cost;
        match spell {
            Some(s) => item(&mut b, &format!("{} (charge: {}, base cost {cost})", display(d, s), display(d, r))),
            None => item(&mut b, &format!("{} (base cost {cost})", display(d, r))),
        }
        for line in world_ritual_effect_lines(d, r, spell) {
            sub_item(&mut b, &line);
        }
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
        let Some(ours) = civ_unit(d, Some(c), class) else { continue };
        match d.unit_classes[class].default_unit_index {
            Some(default) if ours != default => {
                item(&mut b, &format!("{} - ({})", display(d, ours), display(d, default)));
                found = true;
            }
            // A second hero only it has (Herne, the Black Wind, Lucian); its hero is told above.
            Some(default) if world_unit_class(d, class) && info.hero != Some(default) && d.civilizations.keys().all(|o| o == c || civ_unit(d, Some(o), class).is_none()) => {
                item(&mut b, &display(d, ours));
                found = true;
            }
            Some(default) if world_unit_class(d, class) || d.units[default].prereq_civ != Some(c) => {}
            // A class only it has (the Dawn Knight), or a unit of its own in a class all have.
            _ => {
                item(&mut b, &display(d, ours));
                found = true;
            }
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
        // (`prereq_civ_xml`: the rules' `prereq_civ` is never set.)
        let only_ours = d.buildings[ours].prereq_civ_xml == Some(c);
        // A default that is itself one civilization's own (the Bannor Palace) is no building the
        // others replace: each has its own of the class, that civilization too.
        let owned = super::building::default_is_one_civs(d, class);
        let own_default = owned && Some(ours) == default && info.civilization_building_overrides[class].is_some();
        if own_default || ((default.is_some() || only_ours) && Some(ours) != default) {
            match default.filter(|_| !only_ours && !owned) {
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
    // Auto-generated civilization-wide rules (card civs, Doviello, Lanun, Hill Clans) belong under
    // Special Abilities alongside the XML help rather than under Hero.
    let mut special: Vec<String> = Vec::new();
    // This game's (docs/CARDS.md, "New civilizations").
    if let Some(p) = info.unit_promotion {
        special.push(format!("Its land units start with the [LINK=literal]{}[\\LINK] promotion", display(d, p)));
    }
    // This game's (docs/PORTING.md, "The Doviello are few and hardy").
    if info.squad_places_change != 0 {
        let n = info.squad_places_change;
        special.push(format!("{n:+} squad {}", if n.abs() == 1 { "place" } else { "places" }));
    }
    if let Some(p) = info.fighter_promotion {
        let effects = promo_effects(d, p);
        special.push(format!(
            "Its land combat units (of heroes, only its own) start with the [LINK=literal]{}[\\LINK] promotion: {}",
            display(d, p),
            effects.join(", ")
        ));
    }
    if info.fighter_cost_percent != 0 {
        special.push(format!("{:+}%[ICON_PRODUCTION] cost for those units", info.fighter_cost_percent));
    }
    if info.caster_research != 0 {
        special.push(format!(
            "The {} highest-ranked Adepts, Mages, and Archmages in each of its cities give +{n}/+{}/+{} [ICON_RESEARCH] per turn",
            ffh_core::city::yields_culture::STUDYING_CASTERS,
            2 * info.caster_research,
            3 * info.caster_research,
            n = info.caster_research
        ));
    }
    if info.plunder_research_percent != 0 {
        special.push(format!("Raids and captured cities also give [ICON_RESEARCH] equal to {}% of the [ICON_GOLD] taken", info.plunder_research_percent));
    }
    // This game's (ffh-core/src/sidar.rs).
    if info.fades {
        special.push("Its units become [LINK=PROMOTION_HIDDEN]Hidden[\\LINK] at the start of each turn in its borders, unless they attacked or cast a spell last turn".to_string());
    }
    if info.shade_level > 0 {
        special.push(format!("Its living units of level {} or higher return as [LINK=UNIT_SHADE]Shades[\\LINK] when killed", info.shade_level));
        special.push("Shades settled in a lost city move to the capital".to_string());
    }
    // This game's (docs/CARDS.md, Wake the Hill Clans).
    for y in 0..YieldType::NUM {
        let n = info.hills_yield_change[y];
        if n != 0 {
            special.push(format!("{n:+}{} on each of its tiles on hills", YIELD_ICONS[y]));
        }
    }
    if info.embarked_moves_change != 0 {
        let n = info.embarked_moves_change;
        let tiles = if n.abs() == 1 { "tile" } else { "tiles" };
        special.push(format!("{n:+} water {tiles} per turn for its land units in boats"));
    }
    let help = crate::names::text(d, &info.base.help);
    if !info.base.help.is_empty() && help != info.base.help {
        // Some texts bring their own bullets.
        for l in help.split(NEWLINE) {
            let l = l.trim_start_matches("[SPACE]").trim();
            let l = l.strip_prefix("[ICON_BULLET]").unwrap_or(l).trim();
            if !l.is_empty() {
                special.push(l.to_string());
            }
        }
    }
    if !special.is_empty() {
        head(&mut b, "TXT_KEY_MISC_CIV_SPECIAL_ABILITIES");
        for l in special {
            item(&mut b, &l);
        }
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

    /// The buildings and units a trait builds faster are listed with "and" (the entity audit, F1737).
    #[test]
    fn a_traits_lists_read_as_sentences() {
        let d = ffh_data::global();
        let mut long = 0;
        for t in d.traits.keys() {
            let help = trait_help(d, t, None);
            for l in help.split(NEWLINE).filter(|l| l.contains("Production of[SPACE]") || l.contains("Production Speed of[SPACE]")) {
                if l.contains(", ") {
                    assert!(l.contains(", and "), "{l}");
                }
                long += l.contains(" and ") as i32;
            }
        }
        assert!(long > 0, "no trait speeds two things");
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
        assert!(help.contains("Every [SPEED=adaptive:100] turns: choose a trait"), "{help}");
        for l in d.leader_heads.keys().filter(|&l| !d.leader_heads[l].has_trait[d.t::<TraitType>("TRAIT_ADAPTIVE")]) {
            assert!(!leader_help(d, l, None).contains("(permanent)"), "{}", crate::names::name(d, l));
        }
    }

    /// Decius' help says that his alignment is chosen, under each of his civilizations, and no other
    /// leader's does; in a game it shows the alignment he has (the audit's F1288).
    #[test]
    fn a_leader_who_chooses_his_alignment_says_so() {
        let d = ffh_data::global();
        let decius = d.t::<LeaderHeadType>("LEADER_DECIUS");
        let line = "[NEWLINE]Alignment: Good, Neutral, or Evil (chosen at the start of the game)[NEWLINE]";
        for civ in ["CIVILIZATION_BANNOR", "CIVILIZATION_CALABIM", "CIVILIZATION_MALAKIM"] {
            let help = leader_help(d, decius, Some(d.t::<CivilizationType>(civ)));
            assert!(help.contains(line), "{civ}: {help}");
            assert_eq!(help.matches("Alignment: ").count(), 1, "{civ}: {help}");
        }
        for l in d.leader_heads.keys().filter(|&l| l != decius) {
            let help = leader_help(d, l, None);
            assert!(!help.contains("chosen at the start of the game"), "{}: {help}", crate::names::name(d, l));
            if let Some(a) = d.leader_heads[l].alignment {
                assert!(help.contains(&txt(d, "TXT_KEY_ALIGNMENT", &[Arg::S(&display(d, a))])), "{}: {help}", crate::names::name(d, l));
            }
        }
        let mut setup = ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
        setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_CALABIM"));
        setup.players[0].leader = Some(decius);
        let mut g = Game::new(d, setup);
        g.game_init();
        let p = PlayerId(0);
        g.players[p].alignment = Some(d.t::<AlignmentType>("ALIGNMENT_EVIL"));
        let help = player_leader_help(&g, p).unwrap();
        assert!(help.contains("Alignment: Evil") && !help.contains("chosen at the start"), "{help}");
        assert!(!help.contains("Golden Ages gained"), "{help}");
        g.players[p].capitals_claimed.0.push(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
        assert!(player_leader_help(&g, p).unwrap().ends_with("Golden Ages gained from capitals: Bannor"));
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

    /// Every civilization with a world ritual names its world spell, or the ritual where no spell
    /// spends it, on its own page and on its leaders' (the audit's F1115).
    #[test]
    fn every_world_ritual_is_on_the_civilizations_and_the_leaders_page() {
        let d = ffh_data::global();
        let mut n = 0;
        for c in d.civilizations.keys() {
            for (r, spell) in world_rituals(d, c) {
                n += 1;
                let name = spell.map_or_else(|| display(d, r), |s| display(d, s));
                let page = civ_help(d, c);
                assert!(page.contains(&format!("[ICON_BULLET]{name} (")), "{name}: {page}");
                for l in d.leader_heads.keys().filter(|&l| d.civilizations[c].leaders[l] || d.leader_heads[l].minor_leader_of == Some(c)) {
                    let help = leader_help(d, l, Some(c));
                    assert!(help.contains(&txt(d, "TXT_KEY_GLOBAL_SPELL", &[Arg::S(&name)])), "{name}: {help}");
                }
            }
        }
        assert_eq!(n, d.projects.iter().filter(|p| p.world_ritual).count());
        let garrim = leader_help(d, d.t::<LeaderHeadType>("LEADER_GARRIM"), Some(d.t::<CivilizationType>("CIVILIZATION_LUCHUIRP")));
        assert!(garrim.contains("World Spell: Ritual: Upgrade"), "{garrim}");
    }

    /// The units and buildings only one civilization has are among its unique ones, also in a
    /// class without a default (the audit's F512 and F516).
    #[test]
    fn a_civilizations_page_lists_what_only_it_has() {
        let d = ffh_data::global();
        let mut n = 0;
        for b in d.buildings.keys() {
            let Some(c) = d.buildings[b].prereq_civ_xml else { continue };
            n += 1;
            let page = civ_help(d, c);
            assert!(page.contains(&format!("[ICON_BULLET]{}", display(d, b))), "{}: {page}", crate::names::name(d, b));
        }
        assert_eq!(n, 15);
        let knights = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_DAWN_KNIGHTS"));
        let unit = display(d, d.t::<UnitType>("UNIT_DAWN_KNIGHT"));
        assert!(knights.contains(&format!("[SPACE][SPACE][ICON_BULLET]{unit}{NEWLINE}")), "{knights}");
        assert!(!knights.contains(&txt(d, "TXT_KEY_FREE_UNITS_NO", &[])), "{knights}");
        // A hero beside the civilization's own, each once (F1820).
        for (civ, units) in [
            ("CIVILIZATION_KURIOTATES", ["UNIT_HERNE", "UNIT_EURABATRES"]),
            ("CIVILIZATION_LANUN", ["UNIT_BLACK_WIND", "UNIT_GUYBRUSH"]),
            ("CIVILIZATION_DOVIELLO", ["UNIT_LUCIAN", "UNIT_WAR_MACHINE"]),
        ] {
            let page = civ_help(d, d.t::<CivilizationType>(civ));
            for u in units {
                let line = format!("[SPACE][SPACE][ICON_BULLET]{}", display(d, d.t::<UnitType>(u)));
                assert_eq!(page.split(NEWLINE).filter(|l| *l == line).count(), 1, "{u}: {page}");
            }
        }
        assert!(!civ_help(d, d.t::<CivilizationType>("CIVILIZATION_BANNOR")).contains("Herne"));
    }

    /// A palace is each civilization's own: none is said to replace the Bannor's, the default of
    /// the class (the audit's F1355). A building that does replace one all may build still says so.
    #[test]
    fn a_palace_replaces_no_other_civilizations() {
        let d = ffh_data::global();
        let class = d.t::<BuildingClassType>("BUILDINGCLASS_PALACE");
        let mut n = 0;
        for c in d.civilizations.keys() {
            let Some(palace) = civ_building(d, Some(c), class).filter(|_| d.civilizations[c].civilization_building_overrides[class].is_some()) else { continue };
            let page = civ_help(d, c);
            let line = format!("[SPACE][SPACE][ICON_BULLET]{}", display(d, palace));
            assert_eq!(page.split(NEWLINE).filter(|l| *l == line).count(), 1, "{page}");
            assert!(!page.contains("(Bannorian Palace)"), "{page}");
            n += 1;
        }
        assert!(n > 20, "{n}");
        let calabim = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_CALABIM"));
        assert!(calabim.contains("Governor's Manor - (Courthouse)"), "{calabim}");
    }

    /// One bullet a line, whether or not the civilization's text brings its own (the audit's F515).
    #[test]
    fn special_abilities_have_one_bullet_a_line() {
        let d = ffh_data::global();
        for c in d.civilizations.keys() {
            let page = civ_help(d, c);
            assert!(!page.contains("[ICON_BULLET][ICON_BULLET]") && !page.contains("[ICON_BULLET][SPACE]"), "{page}");
        }
        let brood = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_BROOD"));
        assert!(brood.contains("[SPACE][SPACE][ICON_BULLET]It trains Giant Spiders"), "{brood}");
        assert!(brood.contains("[SPACE][SPACE][ICON_BULLET]Hero: the Spider Queen."), "{brood}");
    }

    /// The starting gold is paid only at the start of a game: the help of a leader who can only
    /// join later leaves it out (the audit's F396 and its ten copies).
    #[test]
    fn only_a_leader_who_can_start_a_game_shows_starting_gold() {
        let d = ffh_data::global();
        let line = txt(d, "TXT_KEY_TRAIT_STARTING_GOLD_HELP", &[Arg::N(50)]);
        assert!(line.contains("+50 gold at the start of the game"), "{line}");
        let ingenuity = d.t::<TraitType>("TRAIT_INGENUITY");
        assert!(trait_help(d, ingenuity, None).contains(&line));
        for (leader, shown) in [("LEADER_ARTURUS", true), ("LEADER_MAHALA", true), ("LEADER_BASIUM", false), ("LEADER_TOVIN_CINDERWRIGHT", false), ("LEADER_ENNA_BRAMBLEHOOK", false)] {
            let l = d.t::<LeaderHeadType>(leader);
            assert!(d.leader_heads[l].has_trait[ingenuity], "{leader}");
            let help = leader_help(d, l, None);
            assert_eq!(help.contains(&line), shown, "{leader}: {help}");
            assert!(help.contains(&txt(d, "TXT_KEY_TRAIT_UPGRADE_COST_MODIFIER_HELP", &[Arg::N(-50)])), "{leader}: {help}");
        }
    }

    /// What a trait allows and forbids by a rule: the Command Post (F1122), the techs of the
    /// religions for Agnostic but not for Iconoclast, which shares its flag (F205).
    #[test]
    fn a_trait_says_what_it_allows_and_forbids() {
        let d = ffh_data::global();
        let help = |t: &str| trait_help(d, d.t::<TraitType>(t), None);
        assert!(help("TRAIT_ORGANIZED").contains("[ICON_BULLET]Can build[SPACE]Command Post"), "{}", help("TRAIT_ORGANIZED"));
        assert!(!help("TRAIT_FINANCIAL").contains("Can build"));
        assert!(help("TRAIT_ORGANIZED").contains("Cities choose their city perk at culture level 2 instead of 3"), "{}", help("TRAIT_ORGANIZED"));
        for line in ["+3 gold for each enemy unit killed, except animals", "Raid wars allow 4 squads on enemy land instead of 2"] {
            assert!(help("TRAIT_RAIDERS").contains(line), "{}", help("TRAIT_RAIDERS"));
        }
        assert!(help("TRAIT_ARCANE").contains("[ICON_BULLET]+4 [ICON_COMMERCE] on tiles with mana"), "{}", help("TRAIT_ARCANE"));
        let line = "[ICON_BULLET]Capturing the Bannorian, Malakimite, or Calabimite capital starts a Golden Age (once per civilization)";
        assert!(help("TRAIT_EXILE").contains(line), "{}", help("TRAIT_EXILE"));
        assert!(help("TRAIT_ARCANE").contains("[ICON_BULLET]Starts the game with 1 Adept"), "{}", help("TRAIT_ARCANE"));
        assert!(!help("TRAIT_ARCANE").contains("Potency"), "{}", help("TRAIT_ARCANE"));
        let clan = trait_help(d, d.t::<TraitType>("TRAIT_ARCANE"), Some(d.t::<CivilizationType>("CIVILIZATION_CLAN_OF_EMBERS")));
        assert!(clan.contains("Starts the game with 1 Shaman"), "{clan}");
        assert!(!leader_help(d, d.t::<LeaderHeadType>("LEADER_ORRICK_SOUNDER"), None).contains("Starts the game with"), "a leader who only joins later");
        let techs = "Cannot research the technologies that found religions";
        assert!(help("TRAIT_AGNOSTIC").contains(techs), "{}", help("TRAIT_AGNOSTIC"));
        assert!(!help("TRAIT_ICONOCLAST").contains(techs), "{}", help("TRAIT_ICONOCLAST"));
        let temples = "Cities cannot build the temples of religions";
        assert!(help("TRAIT_AGNOSTIC").contains(temples), "{}", help("TRAIT_AGNOSTIC"));
        assert!(!help("TRAIT_ICONOCLAST").contains(temples), "{}", help("TRAIT_ICONOCLAST"));
    }

    /// The Elohim's page says what only they have, and whose rule the captured cities are (the
    /// audit's F504 and F505); a minor leader's names no card (F1124).
    #[test]
    fn the_elohim_and_the_minor_leaders_say_their_rules() {
        let d = ffh_data::global();
        let elohim = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
        for part in ["Under a Tolerant leader (Ethne, Einion)", "[SPACE][SPACE][ICON_BULLET]Unique Features are revealed", "[SPACE][SPACE][ICON_BULLET]Every [KW=KEYWORD_ARMAGEDDON_CARD]seal[\\KW] of the game and its site are revealed", "[SPACE][SPACE][ICON_BULLET]Wins if Armageddon is"] {
            assert!(elohim.contains(part), "{part}: {elohim}");
        }
        let tolerant = d.t::<TraitType>("TRAIT_TOLERANT");
        for l in ["LEADER_ETHNE", "LEADER_EINION"] {
            assert!(d.leader_heads[d.t::<LeaderHeadType>(l)].has_trait[tolerant], "{l}");
        }
        let minor = leader_help(d, d.t::<LeaderHeadType>("LEADER_ORRICK_SOUNDER"), None);
        assert!(minor.contains("Minor leader: Lanun") && !minor.contains("Sundering"), "{minor}");
    }

    /// The Mercurians' and the Infernals' pages say the rules coded for them, the Lanun's their
    /// boats (the entity audit, F1356, F1357, F1359, F1365, F1713).
    #[test]
    fn the_infernals_the_mercurians_and_the_lanun_say_their_rules() {
        let d = ffh_data::global();
        let page = |c: &str| civ_help(d, d.t::<CivilizationType>(c));
        let mercurians = page("CIVILIZATION_MERCURIANS");
        for part in ["Special Abilities", "Chance to gain an ", "[SPACE][SPACE][ICON_BULLET]The [LINK=RELIGION_THE_ASHEN_VEIL]Ashen Veil[\\LINK] is removed from your cities each turn"] {
            assert!(mercurians.contains(part), "{part}: {mercurians}");
        }
        let infernal = page("CIVILIZATION_INFERNAL");
        for part in [
            "[ICON_BULLET]Cities you found start with 3 population",
            "[ICON_BULLET]Cities you found or take get free buildings",
            "[ICON_BULLET]The [LINK=RELIGION_THE_ORDER]Order[\\LINK] is removed from your cities each turn",
        ] {
            assert!(infernal.contains(part), "{part}: {infernal}");
        }
        for c in d.civilizations.keys() {
            assert_eq!(civ_help(d, c).contains("for its land units in boats"), d.civilizations[c].embarked_moves_change != 0, "{}", crate::names::name(d, c));
        }
        assert!(page("CIVILIZATION_LANUN").contains("[ICON_BULLET]+1 water tile per turn for its land units in boats"));
    }

    /// The Doviello's page says their squads are smaller and their fighters hardier and dearer.
    #[test]
    fn the_doviello_say_they_are_few_and_hardy() {
        let d = ffh_data::global();
        let page = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_DOVIELLO"));
        for part in ["[ICON_BULLET]-1 squad place", "[LINK=literal]Pack-Hardened[\\LINK] promotion: +35% HP, +2 Attack, ", "+25%[ICON_PRODUCTION] cost for those units"] {
            assert!(page.contains(part), "{part}: {page}");
        }
    }

    /// A civilization that only enters during a game says whose technologies it knows, not that it
    /// starts with Crafting or with none (the entity audit, F1364).
    #[test]
    fn a_late_civilization_says_whose_technologies_it_knows() {
        let d = ffh_data::global();
        let mut n = 0;
        for c in d.civilizations.keys().filter(|&c| !d.civilizations[c].playable && crate::names::name(d, c) != "CIVILIZATION_BARBARIAN") {
            let page = civ_help(d, c);
            let techs = page.split("[COLOR_ALT_HIGHLIGHT_TEXT]").nth(1).unwrap();
            assert!(techs.starts_with("Starting Technologies") && techs.contains("[ICON_BULLET]The technologies "), "{page}");
            assert!(!techs.contains("Crafting") && !techs.contains(&txt(d, "TXT_KEY_FREE_TECHS_NO", &[])), "{page}");
            n += 1;
        }
        assert!(n > 2, "{n}");
        let infernal = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_INFERNAL"));
        let host = civ_help(d, d.t::<CivilizationType>("CIVILIZATION_SCORCHED_HOST"));
        assert!(host.contains("[ICON_BULLET]Blasting Powder and the technologies leading to it"), "{host}");
        assert!(infernal.contains("that at least half of the teams know") && infernal.contains("[SPACE][SPACE][ICON_BULLET]Guilds[NEWLINE]"), "{infernal}");
        assert!(infernal.contains("[ICON_BULLET]Sailing"), "{infernal}");
    }

    /// A civilization without a world ritual has no World Spell heading (the entity audit, F1367).
    #[test]
    fn only_a_civilization_with_a_world_ritual_has_the_heading() {
        let d = ffh_data::global();
        let heading = format!("[COLOR_ALT_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", txt(d, "TXT_KEY_GLOBAL_SPELL_PEDIA", &[]));
        for c in d.civilizations.keys() {
            assert_eq!(civ_help(d, c).contains(&heading), !world_rituals(d, c).is_empty(), "{}", crate::names::name(d, c));
        }
        assert!(world_rituals(d, d.t::<CivilizationType>("CIVILIZATION_BROOD")).is_empty());
    }

    /// A leader's help says which religions the rules bar to its player; the Agnostic trait's text
    /// says it for those who have it (the entity audit, F1662).
    #[test]
    fn a_leader_says_which_religions_are_barred() {
        let d = ffh_data::global();
        let help = |l: &str, c: &str| leader_help(d, d.t::<LeaderHeadType>(l), Some(d.t::<CivilizationType>(c)));
        let hyborem = help("LEADER_HYBOREM", "CIVILIZATION_INFERNAL");
        assert!(hyborem.contains("[ICON_BULLET]Can adopt only the Ashen Veil as state religion"), "{hyborem}");
        let basium = help("LEADER_BASIUM", "CIVILIZATION_MERCURIANS");
        assert!(basium.contains("[ICON_BULLET]Cannot adopt the Ashen Veil as state religion"), "{basium}");
        // (Capria's dislikes bind only the AI.)
        for (l, c) in [("LEADER_CASSIEL", "CIVILIZATION_GRIGORI"), ("LEADER_CAPRIA", "CIVILIZATION_BANNOR")] {
            let h = help(l, c);
            assert!(!h.contains("as state religion") && !h.contains("Cannot adopt a state religion"), "{h}");
        }
    }

    /// The Falling of the Wings' Scorched Host (docs/CARDS.md): its help shows its rules.
    #[test]
    fn the_scorched_host_says_what_it_brings() {
        let d = ffh_data::global();
        let host = d.t::<CivilizationType>("CIVILIZATION_SCORCHED_HOST");
        let civ = civ_help(d, host);
        for part in ["Bhall's Brand", "Cinder Angel", "Ashen Seraph", "Pyre", "Flames", "Sariel", "Fusilier", "National Guard", "Blasting Powder"] {
            assert!(civ.contains(part), "{part}: {civ}");
        }
        let leader = leader_help(d, d.t::<LeaderHeadType>("LEADER_SARIEL"), Some(host));
        for part in ["Iconoclast", "Charismatic", "Evil"] {
            assert!(leader.contains(part), "{part}: {leader}");
        }
    }

    /// Every playable civilization shows its distinctive mechanics: Special Abilities, palace
    /// starting resources, world spell effects, trait effects when it has a civ trait, and default
    /// race effects when it has a default race. Auto-generated civ rules sit under Special
    /// Abilities, not under Hero.
    #[test]
    fn every_playable_civilization_describes_its_distinctive_mechanics() {
        let d = ffh_data::global();
        let mut count = 0;
        for c in d.civilizations.keys().filter(|&c| {
            let info = &d.civilizations[c];
            info.playable && !info.base.graphical_only && crate::names::name(d, c) != "CIVILIZATION_RANDOM"
        }) {
            count += 1;
            let page = civ_help(d, c);
            let cname = crate::names::name(d, c);
            assert!(page.contains("Special Abilities"), "{cname}: missing Special Abilities\n{page}");
            assert!(page.contains("Palace") && page.contains("Starting resources:"), "{cname}: missing Palace resources\n{page}");
            if d.civilizations[c].civ_trait.is_some() {
                let section = page.split("[COLOR_ALT_HIGHLIGHT_TEXT]Civilization Trait[COLOR_REVERT]").nth(1).unwrap().split("[COLOR_ALT_HIGHLIGHT_TEXT]").next().unwrap();
                assert!(section.contains("[SPACE][SPACE][SPACE][SPACE][ICON_BULLET]"), "{cname}: civ trait lacks effect lines:\n{section}");
            }
            if d.civilizations[c].default_race.is_some() {
                assert!(page.contains("[COLOR_ALT_HIGHLIGHT_TEXT]Default Race[COLOR_REVERT]"), "{cname}: missing Default Race\n{page}");
            }
            if !world_rituals(d, c).is_empty() {
                let section = page.split("[COLOR_ALT_HIGHLIGHT_TEXT]World Spell[COLOR_REVERT]").nth(1).unwrap().split("[COLOR_ALT_HIGHLIGHT_TEXT]").next().unwrap();
                assert!(section.contains("[SPACE][SPACE][SPACE][SPACE][ICON_BULLET]"), "{cname}: world spell lacks effect lines:\n{section}");
            }
        }
        assert_eq!(count, 19);
        // Doviello's Pack-Hardened and Lanun's boat bonus live under Special Abilities, not Hero.
        for (civ, needle) in [("CIVILIZATION_DOVIELLO", "Pack-Hardened"), ("CIVILIZATION_LANUN", "water tile per turn")] {
            let page = civ_help(d, d.t::<CivilizationType>(civ));
            let special = page.split("[COLOR_ALT_HIGHLIGHT_TEXT]Special Abilities[COLOR_REVERT]").nth(1).unwrap();
            assert!(special.contains(needle), "{civ}: expected {needle:?} under Special Abilities\n{page}");
        }
        // Spot-check signature mechanics of previously undocumented civilizations.
        for (civ, parts) in [
            ("CIVILIZATION_AMURITES", &["Cave of Ancestors", "Spellstaff", "Govannon", "Wellspring"][..]),
            ("CIVILIZATION_CALABIM", &["Feast", "Gift Vampirism", "Governor's Manor", "Elder Councils"][..]),
            ("CIVILIZATION_CLAN_OF_EMBERS", &["Warrens", "Barbarians", "Orcish"][..]),
            ("CIVILIZATION_GRIGORI", &["Adventurers", "cannot adopt a state religion", "Grigorite Tavern"][..]),
            ("CIVILIZATION_HIPPUS", &["Horses", "Horselord", "+1 Movement Range"][..]),
            ("CIVILIZATION_KHAZAD", &["Overflowing", "+40%", "+20% Defense in all cities"][..]),
            ("CIVILIZATION_LANUN", &["+1[ICON_FOOD] on all water tiles", "Pirate Cove", "Seafaring"][..]),
            ("CIVILIZATION_LUCHUIRP", &["Barnaxus", "Blasting Workshop", "Mud Golem", "Ritual: Upgrade"][..]),
            ("CIVILIZATION_SHEAIM", &["Planar Gates", "Armageddon Counter", "Pyre Zombies", "Sundered"][..]),
        ] {
            let page = civ_help(d, d.t::<CivilizationType>(civ));
            for part in parts {
                assert!(page.contains(part), "{civ}: missing {part:?}\n{page}");
            }
        }
    }
}
