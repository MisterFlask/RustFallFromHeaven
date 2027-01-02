//! What a spell does: C++ `CvGameTextMgr::parseSpellHelp` (FfH; its `pcNewline`, each line's
//! start, is the help's line break here), with the promotions the caster needs first, which
//! FFH2's help leaves to the pedia's buttons (Python `CvPediaSpell.placePrereqs`; the rules: C++
//! `CvUnit::canCast`).

use ffh_data::*;

use super::{finish, pattern_mark, the, txt, Arg, NEWLINE};
use crate::names::{self, display};

/// One line of the help: C++ `szBuffer.append(pcNewline); szBuffer.append(gDLL->getText(..))`.
fn line(b: &mut String, d: &GameData, key: &str, args: &[Arg]) {
    b.push_str(NEWLINE);
    b.push_str(&txt(d, key, args));
}

/// Whether spell `s` is the attack of a creature that some spell binds in battle (Firestorm: the
/// Fire Elemental's). A bound creature casts it on each command of its caster, not once as an
/// innate spell (docs/ENGAGEMENTS.md, "Summons").
pub(crate) fn commanded(d: &GameData, s: SpellType) -> bool {
    d.spells[s].unit_prereq.is_some_and(|u| d.battle_summon_spells.iter().any(|&x| d.spells[x].create_unit_type == Some(u)))
}

/// The unit combats promotion `p` is limited to, as a list (`Naval Units`), when they are three at
/// most: a spell gives it to no other unit.
fn only_combats(d: &GameData, p: PromotionType) -> Option<String> {
    let names: Vec<String> = d.promotions[p].unit_combat.iter_enumerated().filter(|&(_, &x)| x).map(|(c, _)| display(d, c).into_owned()).collect();
    match names.as_slice() {
        [a] => Some(a.clone()),
        [a, b] => Some(format!("{a} and {b}")),
        [a, b, c] => Some(format!("{a}, {b}, and {c}")),
        _ => None,
    }
}

/// Who gains promotion `p` of a spell that adds it to many unit combats ([`only_combats`] is
/// `None`): only units with a unit combat type (a Worker, a Settler and an Adventurer have none),
/// except those of the combats the promotion leaves out (`Game::unit_cast_add_promotion`).
fn wide_combats(d: &GameData, p: PromotionType) -> String {
    let left_out: Vec<String> = d.promotions[p].unit_combat.iter_enumerated().filter(|&(_, &x)| !x).map(|(c, _)| display(d, c).into_owned()).collect();
    let except = if left_out.is_empty() { String::new() } else { format!(", except {}", names::and_list(&left_out)) };
    format!("[ICON_BULLET]Only units with a unit combat type gain it{except}")
}

/// What spell `s` does (Civ4 markup, lines joined by `[NEWLINE]`; empty when there is nothing to
/// say). Static: no caster and no player. Every field of the spell is either described here or
/// named as not shown, so that a new field cannot go unnoticed (the build fails until it is
/// listed).
pub fn effects(d: &GameData, s: SpellType) -> String {
    let SpellInfo {
        base,
        promotion_prereq1,
        promotion_prereq2,
        unit_prereq,
        unit_combat_prereq,
        unit_class_prereq,
        unit_in_stack_prereq,
        building_prereq,
        building_class_owned_prereq,
        civilization_prereq,
        corporation_prereq,
        feature_or_prereq1,
        feature_or_prereq2,
        improvement_prereq,
        promotion_in_stack_prereq,
        religion_prereq,
        state_religion_prereq,
        tech_prereq,
        // Whether the AI may cast it, and its weights.
        allow_ai: _,
        ai_weight: _,
        ai_weight_city: _,
        ai_weight_war: _,
        // UI: automatic casting (Sephi's addon), the greyed button when it cannot be cast, the
        // warning before a cast that may start a war (the unit panel shows it).
        allow_auto: _,
        allow_automate_terrain: _,
        display_when_disabled: _,
        causes_war: _,
        adjacent_to_water_only,
        caster_must_be_alive,
        // Read by the rules only, never described by FFH2: a caster that is not a temporary
        // summon, the caster's one cast per turn (and the spells that ignore it), the
        // kind of its damage (resistances), an ability (cast even while spellcasting is
        // disabled), the units it pushes away, the population it adds (its XML help says so).
        caster_no_duration: _,
        has_casted: _,
        ignore_has_casted: _,
        ability: _,
        damage_type,
        battle_only,
        taught_only: _,
        battle_power,
        battle_pattern,
        battle_heal,
        battle_charm,
        battle_wonder,
        wonder_outcome,
        aura,
        battle_summon,
        battle_illusions,
        push: _,
        change_population: _,
        global,
        in_borders_only,
        in_city_only,
        prereq_slave_trade,
        resistable,
        caster_min_level,
        range,
        resist_modify,
        damage,
        damage_limit,
        add_promotion_type1,
        add_promotion_type2,
        add_promotion_type3,
        remove_promotion_type1,
        remove_promotion_type2,
        remove_promotion_type3,
        buff_caster_only,
        convert_unit_type,
        create_building_type,
        create_feature_type,
        create_improvement_type,
        spread_religion,
        create_unit_type,
        create_unit_num,
        copy_casters_promotions,
        permanent_unit_create,
        create_unit_promotion,
        immune_team,
        immune_neutral,
        immune_enemy,
        immune_flying,
        immune_not_alive,
        dispel,
        remove_has_casted,
        sacrifice_caster,
        cost,
        delay,
        immobile_turns,
        miscast_chance,
        // Python callbacks: C++ shows only the XML help for them.
        py_miscast: _,
        py_result: _,
        py_requirement: _,
        once,
        cast_from_selection,
        world_action: _,
        target,
        py_targets: _,
        py_target_label: _,
        ritual_charge,
        place_on_charge,
    } = &d.spells[s];
    let b = &mut String::new();

    // ffh-play's: the promotions the caster needs (C++ `canCast` checks each one that is set).
    // C++ names the spells a promotion allows in that promotion's help instead. A Wonder's outcome
    // is cast without its requirements.
    let promotions: Option<String> = match (promotion_prereq1, promotion_prereq2) {
        (Some(a), Some(c)) => Some(format!("{} and {} promotions", display(d, *a), display(d, *c))),
        (Some(a), None) | (None, Some(a)) => Some(format!("{} promotion", display(d, *a))),
        (None, None) => None,
    };
    if let Some(p) = promotions.as_ref().filter(|_| !*wonder_outcome) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Requires {}", the(p)));
        // (Theocracy: Inquisition.)
        let civics: Vec<String> = d.civics.keys().filter(|&c| d.civics[c].priest_spells.contains(&s)).map(|c| display(d, c).into_owned()).collect();
        if !civics.is_empty() {
            b.push_str(&format!(", or a priest under {}", civics.join(" or ")));
        }
    }

    // (A world spell spends a charge of its world ritual, docs/CARDS.md: no longer once a game.)
    if *global && ritual_charge.is_none() {
        line(b, d, "TXT_KEY_SPELL_GLOBAL", &[]);
    }
    // This game's (docs/DECKS.md): a card's world spell, and a spell cast at a distance.
    if *once && *cast_from_selection {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Cast once a game, by the unit you select");
    } else if *once {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Cast once a game, by any of your units");
    }
    // A world spell the player places (docs/CARDS.md, "World rituals"): its own help says where.
    if let Some(kind) = target.filter(|_| !*place_on_charge) {
        let what = match kind {
            SpellTargetKind::Plot => "a tile",
            SpellTargetKind::City => "a city",
            SpellTargetKind::Unit => "a unit",
            SpellTargetKind::Player => "a player",
            SpellTargetKind::Choice => "one of its options",
        };
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Cast at {what} you choose"));
    }
    // This game's (docs/CARDS.md): a spell that spends a ritual's completion.
    if let Some(ritual) = ritual_charge.filter(|&r| *place_on_charge && d.projects[r].world_ritual) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Placed when its [KW=KEYWORD_WORLD_RITUAL]world ritual[\\KW], {}, completes", display(d, ritual)));
    } else if let Some(ritual) = ritual_charge.filter(|&r| d.projects[r].world_ritual) {
        b.push_str(NEWLINE);
        if target.is_some() {
            // (The caster of one cast from the selection matters: its own help says which can.)
            let by = if *cast_from_selection { "" } else { ", by any unit of yours" };
            b.push_str(&format!("[ICON_BULLET]Cast when its [KW=KEYWORD_WORLD_RITUAL]world ritual[\\KW], {}, completes{by}", display(d, ritual)));
        } else {
            b.push_str(&format!("[ICON_BULLET]Takes effect when its [KW=KEYWORD_WORLD_RITUAL]world ritual[\\KW], {}, completes", display(d, ritual)));
        }
    } else if let Some(ritual) = ritual_charge {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Cast by a unit in a city of yours that has completed {} ritual; it spends that completion", the(&display(d, *ritual))));
    }
    if *prereq_slave_trade {
        line(b, d, "TXT_KEY_SPELL_PREREQ_SLAVE_TRADE", &[]);
    }
    if *caster_min_level != 0 {
        line(b, d, "TXT_KEY_SPELL_CASTER_MIN_LEVEL", &[Arg::N(*caster_min_level)]);
    }
    if *caster_must_be_alive {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Caster must be a living unit");
    }
    if let Some(x) = building_prereq {
        line(b, d, "TXT_KEY_SPELL_BUILDING_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = building_class_owned_prereq {
        line(b, d, "TXT_KEY_SPELL_BUILDINGCLASS_OWNED_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = civilization_prereq.filter(|_| *place_on_charge) {
        // Placed by the player: no unit "uses" it.
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]World spell of {}.", the(d.civ_people(x))));
    } else if let Some(x) = civilization_prereq {
        line(b, d, "TXT_KEY_SPELL_CIVILIZATION_PREREQ", &[Arg::S(&display(d, *x)), Arg::S(d.civ_article(*x))]);
    }
    if let Some(x) = corporation_prereq {
        // FFH2 has no text for this key (no FFH2 spell needs a corporation): the port adds it
        // (tools/vendor_xml.py `PORT_TEXT`), as the rules check it (the corporation in the
        // caster's city).
        line(b, d, "TXT_KEY_SPELL_CORPORATION_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(f) = feature_or_prereq1 {
        match feature_or_prereq2 {
            None => line(b, d, "TXT_KEY_SPELL_FEATURE_PREREQ", &[Arg::S(&display(d, *f))]),
            Some(g) => line(
                b,
                d,
                "TXT_KEY_SPELL_FEATURE2_PREREQ",
                &[Arg::S(&display(d, *f)), Arg::S(&display(d, *g))],
            ),
        }
    }
    if let Some(x) = improvement_prereq {
        line(b, d, "TXT_KEY_SPELL_IMPROVEMENT_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = promotion_in_stack_prereq {
        line(b, d, "TXT_KEY_SPELL_PROMOTION_IN_STACK_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = religion_prereq {
        line(b, d, "TXT_KEY_SPELL_RELIGION_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = state_religion_prereq {
        line(b, d, "TXT_KEY_SPELL_STATE_RELIGION_PREREQ", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = tech_prereq {
        if d.techs[*x].card.is_some() {
            // A stronghold's Wonder (docs/CARDS.md, section 1): held, never researched.
            b.push_str(NEWLINE);
            b.push_str(&super::fill("[ICON_BULLET]Requires the [LINK=literal]%s1[\\LINK] Wonder", &[Arg::S(&display(d, *x))]));
        } else {
            line(b, d, "TXT_KEY_SPELL_TECH_PREREQ", &[Arg::S(&display(d, *x))]);
        }
    }
    // The unit, unit combat or unit class that casts it: C++ says all three in the unit's words
    // ("Can only be used by a Naval Units.").
    // (A unit type that is taught the spell, `battle_spell`, casts it whatever its prerequisites.)
    let taught: Vec<UnitType> = if unit_prereq.is_some() { d.units.keys().filter(|&u| d.units[u].magic.spell == Some(s)).collect() } else { Vec::new() };
    if let Some(x) = unit_prereq {
        let users: Vec<String> = std::iter::once(*x).chain(taught.iter().copied().filter(|u| u != x)).map(|u| super::with_article(&format!("[LINK=literal]{}[\\LINK]", display(d, u)))).collect();
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Can only be used by {}.", names::or_list(&users)));
    }
    if let Some(x) = unit_combat_prereq {
        // C++ reuses the unit's key ("by a Naval Units."): a unit combat is plural.
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Can only be used by [LINK=literal]{}[\\LINK].", display(d, *x)));
    }
    if let Some(x) = unit_class_prereq {
        // One civilization's spell: its own unit of the class (the Doviello's Beastman, no Warrior).
        let own = civilization_prereq.and_then(|c| d.civ_unit(c, *x));
        let name = own.map_or_else(|| display(d, *x), |u| display(d, u));
        // Any civilization's: the units that replace the class's own can cast it too (Drown: the
        // Doviello's Beastman and the Calabim's Bloodpet).
        let mut names = vec![name.into_owned()];
        if civilization_prereq.is_none() {
            for u in d.civilizations.keys().filter_map(|c| d.civ_unit(c, *x)) {
                let n = display(d, u).into_owned();
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        let links: Vec<String> = names.iter().map(|n| format!("[LINK=literal]{n}[\\LINK]")).collect();
        match links.as_slice() {
            [_] => line(b, d, "TXT_KEY_SPELL_UNIT_PREREQ", &[Arg::S(&names[0])]),
            many => {
                b.push_str(NEWLINE);
                b.push_str(&format!("[ICON_BULLET]Can only be used by {}.", super::with_article(&names::or_list(many))));
            }
        }
    }
    if let Some(x) = unit_in_stack_prereq {
        line(b, d, "TXT_KEY_SPELL_UNIT_IN_STACK_PREREQ", &[Arg::S(&display(d, *x))]);
    }

    // What it does.
    // ffh-play's (this game's rules: docs/ENGAGEMENTS.md, "Battle spells").
    let battle = (*battle_only || *damage > 0 || *battle_power > 0 || *battle_heal > 0 || battle_charm.is_some()) && battle_wonder.is_empty() && battle_illusions.is_none();
    if let Some(i) = battle_illusions {
        b.push_str(NEWLINE);
        b.push_str(&format!(
            "[ICON_BULLET]Battle spell: {} illusory soldiers of {} HP each take free cells of the caster's side (the front row first); they do not act, vanish when a spell hits them and exist only in the battle; cast with the caster's first spell action",
            i.count, i.hp
        ));
    }
    if battle {
        b.push_str(NEWLINE);
        let cast = if commanded(d, s) {
            let mut cast = "as a bound summon, cast each time its caster commands it, at full strength".to_string();
            for &u in &taught {
                cast.push_str(&format!("; cast by the spell actions of {}", super::with_article(&display(d, u))));
            }
            cast
        } else {
            "cast by the caster's spell actions in a battle".to_string()
        };
        b.push_str(&battle_line(d, *wonder_outcome, &cast, damage_type, *battle_power, *battle_pattern, *battle_heal, battle_charm.as_ref()));
    }
    if !battle_wonder.is_empty() {
        let total: i32 = battle_wonder.iter().map(|&(_, w)| w.max(0)).sum();
        let each: Vec<String> = battle_wonder.iter().map(|&(o, w)| format!("{} ({w} in {total})", display(d, o))).collect();
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; each cast is one of: {}", each.join(", ")));
    }
    // A unit that knows it but has no spell action casts it as its innate spell (docs/ENGAGEMENTS.md,
    // "Battle spells"; `GameData::engage_innate_spell`).
    let innate = !*wonder_outcome && battle_illusions.is_none() && (battle || !battle_wonder.is_empty());
    if innate {
        b.push_str(NEWLINE);
        b.push_str(if !commanded(d, s) {
            "[ICON_BULLET][KW=KEYWORD_INNATE]Innate[\\KW] for a unit without spell actions (one spell: its highest tier's)"
        } else if taught.is_empty() {
            "[ICON_BULLET][KW=KEYWORD_INNATE]Innate[\\KW] when not a bound summon"
        } else {
            "[ICON_BULLET][KW=KEYWORD_INNATE]Innate[\\KW] for a unit without spell actions that is not a bound summon"
        });
    }
    if *wonder_outcome {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Cast only as an outcome of Wonder");
    }
    if *aura {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET][KW=KEYWORD_AURA]Aura[\\KW]");
    }
    if *battle_summon {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET][KW=KEYWORD_BOUND_SUMMON]Bound summon[\\KW]. Bind it on the unit panel. Each attack by the caster commands all surviving bound summons.");
    }
    if *battle_only {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Cannot be cast on the map");
        // Its map fields (damage, range, war) apply only where Read the Grimoire or Wonder casts it on
        // the map; the Grimoire's own help says what they do.
        return finish(std::mem::take(b));
    }
    if let Some(u) = create_unit_type {
        let unit = display(d, *u);
        if *create_unit_num == 1 {
            line(b, d, "TXT_KEY_SPELL_SUMMON_UNIT", &[Arg::S(&unit)]);
        } else {
            line(b, d, "TXT_KEY_SPELL_SUMMON_UNIT_MULTIPLE", &[Arg::N(*create_unit_num), Arg::S(&unit)]);
        }
        if *permanent_unit_create {
            // On the same line.
            b.push_str(&txt(d, "TXT_KEY_SPELL_SUMMON_UNIT_PERMANENT", &[]));
            // Its limit (`Game::unit_create_unit_refusal`), tested before the cast only: fewer of its
            // class than units of the player with the spell's promotions and religion (every unit,
            // when it asks for none). A cast that makes several (the Summoner trait, Twincast, a
            // Graveyard) can end above that number.
            let with: Vec<String> = promotions.iter().cloned().chain(religion_prereq.map(|r| format!("{} religion", display(d, r)))).map(|x| the(&x)).collect();
            if !with.is_empty() {
                b.push_str(NEWLINE);
                b.push_str(&format!("[ICON_BULLET]Can be cast only while you have fewer [LINK=literal]{unit}[\\LINK] units than units with {}", names::and_list(&with)));
            }
        } else if !*battle_summon {
            // (`Game::unit_init_summon`: a duration of 2, one of it gone with the cast.)
            b.push_str(NEWLINE);
            b.push_str("[ICON_BULLET]Lasts until the start of your next turn");
        }
        if *copy_casters_promotions {
            line(b, d, "TXT_KEY_SPELL_COPY_CASTERS_PROMOTIONS", &[]);
        }
    }
    if let Some(x) = create_unit_promotion {
        line(b, d, "TXT_KEY_SPELL_CREATE_UNIT_PROMOTION", &[Arg::S(&display(d, *x))]);
    }
    if *damage != 0 {
        line(b, d, "TXT_KEY_SPELL_DAMAGE", &[Arg::N(*damage), Arg::N(*damage_limit)]);
        // (`Game::unit_cast_damage` skips its tile.)
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Does not damage units on the caster's tile");
    }
    // The promotions it adds and removes (the second and third only with the first), on the
    // caster alone, its stack, or the units in range.
    if let Some(first) = add_promotion_type1 {
        for q in [Some(*first), *add_promotion_type2, *add_promotion_type3].into_iter().flatten() {
            let name = display(d, q);
            if *buff_caster_only {
                line(b, d, "TXT_KEY_SPELL_ADD_PROMOTION_CASTER", &[Arg::S(&name)]);
            } else if let Some(who) = only_combats(d, q) {
                b.push_str(NEWLINE);
                let place = if *range == 0 { format!("all {who} in the caster's stack") } else { format!("{who} within {} range", *range) };
                b.push_str(&super::fill(&format!("[ICON_BULLET]Adds the [LINK=literal]%s1[\\LINK] promotion to {place}"), &[Arg::S(&name)]));
            } else {
                if *range == 0 {
                    line(b, d, "TXT_KEY_SPELL_ADD_PROMOTION", &[Arg::S(&name)]);
                } else {
                    line(b, d, "TXT_KEY_SPELL_ADD_PROMOTION_AT_RANGE", &[Arg::S(&name), Arg::N(*range)]);
                }
                b.push_str(NEWLINE);
                b.push_str(&wide_combats(d, q));
            }
        }
    }
    if let Some(first) = remove_promotion_type1 {
        for q in [Some(*first), *remove_promotion_type2, *remove_promotion_type3].into_iter().flatten() {
            let name = display(d, q);
            if *buff_caster_only {
                line(b, d, "TXT_KEY_SPELL_REMOVE_PROMOTION_CASTER", &[Arg::S(&name)]);
            } else {
                line(b, d, "TXT_KEY_SPELL_REMOVE_PROMOTION", &[Arg::S(&name)]);
            }
        }
    }
    // The range, when the promotions it adds did not say it.
    if *range != 0 && add_promotion_type1.is_none() {
        line(b, d, "TXT_KEY_SPELL_RANGE", &[Arg::N(*range)]);
    }
    if let Some(x) = convert_unit_type {
        line(b, d, "TXT_KEY_SPELL_CONVERT_UNIT", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = create_building_type {
        line(b, d, "TXT_KEY_SPELL_CREATE_BUILDING", &[Arg::S(&display(d, *x))]);
        // It stands only while a unit that knows the spell is in the city (`unit_keeps_building`).
        if d.buildings[*x].requires_caster {
            line(b, d, "TXT_KEY_BUILDING_REQUIRES_CASTER", &[]);
        }
    }
    if let Some(x) = create_feature_type {
        line(b, d, "TXT_KEY_SPELL_CREATE_FEATURE", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = create_improvement_type {
        line(b, d, "TXT_KEY_SPELL_CREATE_IMPROVEMENT", &[Arg::S(&display(d, *x))]);
    }
    if let Some(x) = spread_religion {
        line(b, d, "TXT_KEY_SPELL_SPREAD_RELIGION", &[Arg::S(&display(d, *x))]);
    }
    if *dispel {
        line(b, d, "TXT_KEY_SPELL_DISPEL", &[]);
    }
    // The XML help (in the middle, as C++ puts it).
    let help = names::text(d, &base.help);
    if !base.help.is_empty() && help != base.help && !help.trim().is_empty() {
        b.push_str(NEWLINE);
        b.push_str(help);
    }

    // Who it affects and where it can be cast.
    if *resistable {
        if *resist_modify != 0 {
            line(b, d, "TXT_KEY_SPELL_RESIST_WITH_MODIFY", &[Arg::N(*resist_modify)]);
        } else {
            line(b, d, "TXT_KEY_SPELL_RESIST", &[]);
        }
    }
    if *adjacent_to_water_only {
        line(b, d, "TXT_KEY_SPELL_ADJACENT_TO_WATER_ONLY", &[]);
    }
    if *in_borders_only && *in_city_only {
        line(b, d, "TXT_KEY_SPELL_IN_BORDERS_AND_CITY_ONLY", &[]);
    } else {
        if *in_borders_only {
            line(b, d, "TXT_KEY_SPELL_IN_BORDERS_ONLY", &[]);
        }
        if *in_city_only {
            line(b, d, "TXT_KEY_SPELL_IN_CITY_ONLY", &[]);
        }
    }
    let immune = match (*immune_team, *immune_neutral, *immune_enemy) {
        (true, false, false) => Some("TXT_KEY_SPELL_IMMUNE_TEAM"),
        (false, true, false) => Some("TXT_KEY_SPELL_IMMUNE_NEUTRAL"),
        (false, false, true) => Some("TXT_KEY_SPELL_IMMUNE_ENEMY"),
        (true, true, false) => Some("TXT_KEY_SPELL_IMMUNE_TEAM_NEUTRAL"),
        (true, false, true) => Some("TXT_KEY_SPELL_IMMUNE_TEAM_ENEMY"),
        (false, true, true) => Some("TXT_KEY_SPELL_IMMUNE_NEUTRAL_ENEMY"),
        (true, true, true) => Some("TXT_KEY_SPELL_IMMUNE_TEAM_NEUTRAL_ENEMY"),
        (false, false, false) => None,
    };
    if let Some(key) = immune {
        line(b, d, key, &[]);
    }
    if *immune_flying {
        line(b, d, "TXT_KEY_SPELL_IMMUNE_FLYING", &[]);
    }
    if *immune_not_alive {
        line(b, d, "TXT_KEY_SPELL_IMMUNE_NOT_ALIVE", &[]);
    }
    if *remove_has_casted {
        line(b, d, "TXT_KEY_SPELL_REMOVE_HAS_CASTED", &[]);
    }
    // Its price: C++ adds the active player's upgrade cost modifier to a conversion's cost; no
    // player here, so the base cost.
    // (One that pays its caster says so in its help.)
    if *cost > 0 {
        line(b, d, "TXT_KEY_SPELL_COST", &[Arg::N(*cost)]);
    }
    if *delay != 0 {
        line(b, d, "TXT_KEY_SPELL_DELAY", &[Arg::N(*delay)]);
    }
    if *miscast_chance != 0 {
        line(b, d, "TXT_KEY_SPELL_MISCAST_CHANCE", &[Arg::N(*miscast_chance)]);
    }
    // The timer loses a turn as its victim's turn starts, before it can act: it holds the victim for
    // one of its own turns less.
    match *immobile_turns - 1 {
        n if n < 1 => {}
        1 => {
            b.push_str(NEWLINE);
            b.push_str("[ICON_BULLET]Units cannot move on their next turn");
        }
        n => line(b, d, "TXT_KEY_SPELL_IMMOBILE_TURNS", &[Arg::N(n)]),
    }
    if *sacrifice_caster {
        line(b, d, "TXT_KEY_SPELL_SACRIFICE_CASTER", &[]);
    }
    finish(std::mem::take(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str) -> String {
        let d = ffh_data::global();
        effects(d, d.t::<SpellType>(name))
    }

    fn has_placeholder(t: &str) -> bool {
        t.as_bytes().windows(3).any(|w| w[0] == b'%' && matches!(w[1], b'd' | b'D' | b's' | b'F') && w[2].is_ascii_digit())
    }

    /// A spell whose building goes with its caster says so, once (the entity audit, F1770).
    #[test]
    fn a_building_that_needs_its_caster_says_so() {
        let d = ffh_data::global();
        let mut n = 0;
        for s in d.spells.keys() {
            let needs = d.spells[s].create_building_type.is_some_and(|b| d.buildings[b].requires_caster);
            let text = effects(d, s);
            assert_eq!(text.matches("Removed if the caster leaves the city").count(), usize::from(needs), "{}: {text}", names::name(d, s));
            assert!(!text.contains("While the caster stays"), "{text}");
            n += usize::from(needs);
        }
        assert!(n >= 4, "Hope, Inspiration, Wall of Stone, Unyielding Order: {n}");
    }

    #[test]
    fn known_spells_say_what_they_do() {
        let haste = of("SPELL_HASTE");
        assert!(haste.starts_with("[ICON_BULLET]Requires the Body I and Channeling I promotions[NEWLINE]"), "{haste}");
        for part in [
            "[ICON_BULLET]Adds the [LINK=literal]Hasted[\\LINK] promotion to all units in the caster's stack",
            "[ICON_BULLET]Removes the [LINK=literal]Slow[\\LINK] promotion",
            "[ICON_BULLET]Only affects units on your team",
            "[ICON_BULLET]Only affects living targets",
        ] {
            assert!(haste.contains(part), "{part}: {haste}");
        }

        let fireball = of("SPELL_FIREBALL");
        assert_eq!(
            fireball,
            "[ICON_BULLET]Requires the Fire II promotion[NEWLINE][ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; Fire damage, power 100%, 50% splash on adjacent units[NEWLINE][ICON_BULLET][KW=KEYWORD_INNATE]Innate[\\KW] for a unit without spell actions (one spell: its highest tier's)[NEWLINE][ICON_BULLET]Cannot be cast on the map"
        );
        // The sphere spells in battle: a damage spell's power and pattern, a charm, a heal.
        for (spell, line) in [
            ("SPELL_FIREBOLT", "[ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; Fire damage, power 120%, one target"),
            ("SPELL_KEEN_EDGE", "[ICON_BULLET]Battle spell: own front row, for the battle: +20% damage dealt; cast as the battle opens, at no action (a unit casts one charm or hex at most: its highest tier's; a caster casts none of a lower tier than its damage spell)"),
            ("SPELL_CHILL", "[ICON_BULLET]Battle spell: enemy front row, for the battle: +5% damage taken, -15 evasion, -3 speed; cast as the battle opens, at no action (a unit casts one charm or hex at most: its highest tier's; a caster casts none of a lower tier than its damage spell)"),
            ("SPELL_HEALING_LIGHT", "[ICON_BULLET]Battle spell: [KW=KEYWORD_HEAL]heals[\\KW] 32 HP with [KW=KEYWORD_SWEEP]Sweep[\\KW]; cast in place of the caster's damage spell when an ally lacks half of it or more"),
        ] {
            let text = of(spell);
            assert!(text.contains(line), "{spell}: {text}");
            assert!(text.ends_with("[ICON_BULLET]Cannot be cast on the map"), "{spell}: {text}");
        }
        // Wonder: its roll in a battle, and its map spell.
        let wonder = of("SPELL_WONDER");
        assert!(wonder.contains("[ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; each cast is one of: Wonder: Starfall (3 in 18), "), "{wonder}");
        assert!(!wonder.contains("Cannot be cast on the map"), "{wonder}");
        let smite = of("SPELL_WONDER_SMITE");
        assert!(smite.contains("[ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; power 300%, one target[NEWLINE][ICON_BULLET]Cast only as an outcome of Wonder"), "{smite}");
        // A permanent summon says so on its line.
        let skeleton = of("SPELL_RAISE_SKELETON");
        assert!(skeleton.contains("[ICON_BULLET]Summons a [LINK=literal]Skeleton[\\LINK]. (permanent)"), "{skeleton}");
        // A temporary one cast on the map says when it ends; a bound summon has its keyword.
        for (spell, temporary) in [("SPELL_FLOATING_EYE", true), ("SPELL_SEVER", true), ("SPELL_BREATH_FIRE", true), ("SPELL_FIREBALL_BARGE", true), ("SPELL_RAISE_SKELETON", false), ("SPELL_SUMMON_BALOR", false)] {
            let t = of(spell);
            assert_eq!(t.contains("[NEWLINE][ICON_BULLET]Lasts until the start of your next turn"), temporary, "{spell}: {t}");
        }
        let balor = of("SPELL_SUMMON_BALOR");
        assert!(balor.contains("Requires the Channeling III and Divine promotions"), "{balor}");
        assert!(balor.contains("Caster must have the [LINK=literal]"), "{balor}");

        // A world spell: a charge of its ritual, one civilization, a tech, then its XML help.
        let seas = of("SPELL_RAGING_SEAS");
        assert!(!seas.contains("once per game"), "{seas}");
        for part in [
            "[ICON_BULLET]Cast when its [KW=KEYWORD_WORLD_RITUAL]world ritual[\\KW], Ritual: Raging Seas, completes, by any unit of yours",
            "[ICON_BULLET]Can only be used by [LINK=literal]Lanun[\\LINK]",
            "[ICON_BULLET]Requires the [LINK=literal]Optics[\\LINK] technology",
        ] {
            assert!(seas.contains(part), "{part}: {seas}");
        }
        let d = ffh_data::global();
        let help = names::text(d, &d.spells[d.t::<SpellType>("SPELL_RAGING_SEAS")].base.help);
        assert!(seas.ends_with(help), "{seas}");
        // One without a target takes effect without its hero, with its ritual's tech.
        let whisper = of("SPELL_HYBOREMS_WHISPER");
        assert!(whisper.contains("[ICON_BULLET]Requires the [LINK=literal]Way of the Wicked[\\LINK] technology"), "{whisper}");
        for (spell, civ) in [("SPELL_HYBOREMS_WHISPER", "Hell"), ("SPELL_DIVINE_RETRIBUTION", "Heaven")] {
            let text = of(spell);
            assert!(!text.contains("Can only be used by a ") && !text.contains("Can only be used by an "), "{text}");
            assert!(text.contains(&format!("Can only be used by [LINK=literal]{civ}[")), "{text}");
        }

        // A spell that pays its caster does not "cost" the gold.
        let sell = of("SPELL_SLAVE_TRADE_SELL");
        assert!(sell.contains("[ICON_BULLET]Gives 10 gold") && !sell.contains("-10"), "{sell}");

        // A battle spell: its battle line, none of its map fields.
        let maelstrom = of("SPELL_MAELSTROM");
        assert!(maelstrom.contains("[ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; Lightning damage, power 100%, 50% splash on adjacent units"), "{maelstrom}");
        assert!(!maelstrom.contains("Damages units") && !maelstrom.contains("Range"), "{maelstrom}");
        let snowfall = of("SPELL_SNOWFALL");
        assert!(snowfall.contains("[ICON_BULLET]Damages units about 40%, to a limit of 80% damage."), "{snowfall}");
        assert!(snowfall.contains("[ICON_BULLET]Range: 1"), "{snowfall}");
        // Its text was written but no row named it (the audit's F1887).
        let explore = of("SPELL_EXPLORE_LAIR_RUINS");
        assert!(explore.contains("Ends the unit's moves, and gives it 1 experience"), "{explore}");
    }

    /// A Wonder's outcome comes when the Wonder rolls it, without its own requirements.
    #[test]
    fn a_wonders_outcomes_ask_no_promotion_and_are_not_opening_charms() {
        assert!(of("SPELL_WONDER_BACKFIRE").contains("[ICON_BULLET]Battle spell: own side, for the battle: -15 accuracy[NEWLINE][ICON_BULLET]Cast only as an outcome of Wonder"));
        assert!(of("SPELL_WONDER_RENEWAL").contains("48 HP with [KW=KEYWORD_SWEEP]Sweep[\\KW][NEWLINE][ICON_BULLET]Cast only as an outcome of Wonder"));
        assert!(of("SPELL_WONDER_BUTTERFLIES").contains("[ICON_BULLET]Battle spell: no effect[NEWLINE]"));
        let d = ffh_data::global();
        for s in d.spells.keys().filter(|&s| d.spells[s].wonder_outcome) {
            let t = effects(d, s);
            assert!(!t.contains("cast as the battle opens") && !t.contains("in place of the caster's damage spell"), "{t}");
            assert!(!t.contains("[ICON_BULLET]Requires the "), "{t}");
        }
    }

    /// A spell that damages on the map is its caster's damage spell in a battle too.
    #[test]
    fn a_map_damage_spell_says_what_it_does_in_battle() {
        for (spell, kind) in [("SPELL_SNOWFALL_GREATOR", "Cold"), ("SPELL_RING_OF_FLAMES", "Fire")] {
            let t = of(spell);
            assert!(t.contains(&format!("[ICON_BULLET]Battle spell: cast by the caster's spell actions in a battle; {kind} damage, power 100%, 50% splash on adjacent units")), "{t}");
        }
    }

    /// An item taken out of its city's wonder: the city loses the building, and gets it back only
    /// where a Drop spell builds it (the Infernal Grimoire has none).
    #[test]
    fn taking_an_item_from_its_wonder_says_whether_it_can_return() {
        let d = ffh_data::global();
        let mut taken = 0;
        for s in d.spells.keys().filter(|&s| d.spells[s].py_result.starts_with("spellTakeEquipmentBuilding(")) {
            let t = effects(d, s);
            let returns = d.spells.keys().any(|x| d.spells[x].create_building_type.is_some() && d.spells[x].create_building_type == d.spells[s].building_prereq);
            assert!(t.contains("the city loses the building"), "{t}");
            assert_eq!(t.contains("until the item is dropped in a city again"), returns, "{t}");
            assert_eq!(t.contains("the item cannot be dropped in a city again"), !returns, "{t}");
            taken += 1;
        }
        assert_eq!(taken, 4);
    }

    /// The Vicar founds the Temple of the Empyrean, not the Luridus.
    #[test]
    fn the_empyrean_temple_names_its_caster() {
        let t = of("SPELL_FOUND_TEMPLE_OF_THE_EMPYREAN");
        assert!(t.contains("Vicar") && !t.contains("Luridus"), "{t}");
    }

    /// The attack of a bound creature: cast on command at full attack, innate only when unbound.
    #[test]
    fn a_creatures_attack_is_cast_on_command() {
        for spell in ["SPELL_CHAIN_LIGHTNING", "SPELL_DELUGE", "SPELL_FINGER_OF_DEATH", "SPELL_FIRESTORM", "SPELL_FROST_LANCE", "SPELL_SOLAR_WRATH"] {
            let t = of(spell);
            assert!(t.contains("[ICON_BULLET]Battle spell: as a bound summon, cast each time its caster commands it, at full strength; "), "{spell}: {t}");
            assert!(t.contains("Innate[\\KW] when not a bound summon"), "{spell}: {t}");
            assert!(!t.contains("the caster's spell actions"), "{spell}: {t}");
        }
        // The Lich-Prince is taught the Spectre's, and casts it with its own spell actions.
        let grip = of("SPELL_DEATH_GRIP");
        assert!(grip.contains("Can only be used by a [LINK=literal]Spectre[\\LINK] or a [LINK=literal]Lich-Prince[\\LINK]."), "{grip}");
        assert!(grip.contains("at full strength; cast by the spell actions of a Lich-Prince; "), "{grip}");
    }

    #[test]
    fn requirements_name_what_the_player_can_have() {
        // A stronghold's Wonder is no technology.
        for spell in ["SPELL_BUY_OUT", "SPELL_GILDED_LEGION"] {
            let t = of(spell);
            assert!(t.contains("[\\LINK] Wonder") && !t.contains(" technology"), "{t}");
        }
        // Every unit of the class where any civilization may cast it; the Doviello's own of theirs.
        assert!(of("SPELL_DROWN").contains("used by a [LINK=literal]Warrior[\\LINK], [LINK=literal]Beastman[\\LINK], or [LINK=literal]Bloodpet[\\LINK]."), "{}", of("SPELL_DROWN"));
        assert!(of("SPELL_UPGRADE_DOVIELLO_AXEMAN").contains("used by a [LINK=literal]Beastman[\\LINK]."));
        assert!(of("SPELL_UPGRADE_DOVIELLO_CHAMPION").contains("used by a [LINK=literal]Sons of Asena[\\LINK]."));
        // Who cannot Wane, and how many Shades there may be; a living caster for every spell that asks it.
        let wane = of("SPELL_WANE");
        assert!(wane.contains("[ICON_BULLET]Cannot be used by Animals, Beasts, or immortal units") && wane.contains("at most 4 "), "{wane}");
        let d = ffh_data::global();
        for s in d.spells.keys() {
            assert_eq!(effects(d, s).contains("[ICON_BULLET]Caster must be a living unit"), d.spells[s].caster_must_be_alive, "{}", names::name(d, s));
        }
    }

    #[test]
    fn effects_name_their_limits() {
        // Only the unit combats the promotion allows gain it.
        for (spell, who) in [
            ("SPELL_FAIR_WINDS", "all Naval Units in the caster's stack"),
            ("SPELL_FLAMING_ARROWS", "all Archery Units in the caster's stack"),
            ("SPELL_POISONED_BLADE", "all Recon Units in the caster's stack"),
            ("SPELL_RUST", "Melee Units within 1 range"),
        ] {
            let t = of(spell);
            assert!(t.contains(&format!(" promotion to {who}")), "{spell}: {t}");
        }
        // The wide ones: no unit without a unit combat type, and which types are left out.
        for (spell, except) in [
            ("SPELL_HASTE", ", except Siege Weapons and Naval Units"),
            ("SPELL_COURAGE", ", except Siege Weapons, Naval Units, and Beast Units"),
            ("SPELL_BLESS", ", except Siege Weapons, Animal Units, and Naval Units"),
        ] {
            let t = of(spell);
            assert!(t.contains(&format!("all units in the caster's stack[NEWLINE][ICON_BULLET]Only units with a unit combat type gain it{except}[NEWLINE]")), "{spell}: {t}");
        }
        assert!(!of("SPELL_FAIR_WINDS").contains("unit combat type"));
        // A permanent summon: the count the cast tests, which a doubled cast can pass.
        let tiger = of("SPELL_SUMMON_TIGER");
        assert!(tiger.contains("(permanent)[NEWLINE][ICON_BULLET]It cannot move or cast on the turn it is summoned[NEWLINE][ICON_BULLET]Can be cast only while you have fewer [LINK=literal]Tiger[\\LINK] units than units with the Channeling II and Divine promotions and the "), "{tiger}");
        assert!(!of("SPELL_CREATE_BATTERING_RAM").contains("while you have fewer"), "every unit counts for it");
        // The victim's own lost turns: the timer less the tick at the start of its turn.
        for (spell, text) in [("SPELL_ENTANGLE", "Units cannot move on their next turn"), ("SPELL_BLINDING_LIGHT", "Units cannot move on their next turn"), ("SPELL_SPORES", "Units cannot move on their next 2 turns")] {
            let t = of(spell);
            assert!(t.contains(&format!("[ICON_BULLET]{text}")), "{spell}: {t}");
        }
    }

    /// A unit a spell makes or takes is held for the rest of the turn (the entity audit, F1940).
    #[test]
    fn a_unit_held_on_the_turn_of_the_cast_says_so() {
        let d = ffh_data::global();
        let (mut made, mut summoned) = (0, 0);
        for s in d.spells.keys().filter(|&s| !d.spells[s].battle_only) {
            let (info, t) = (&d.spells[s], effects(d, s));
            if info.convert_unit_type.is_some() {
                assert!(t.contains("[ICON_BULLET]The new unit cannot move or cast on the turn it is made"), "{t}");
                made += 1;
            }
            if info.permanent_unit_create {
                assert!(t.contains("(permanent)[NEWLINE][ICON_BULLET]It cannot move or cast on the turn it is summoned"), "{t}");
                summoned += 1;
            }
        }
        assert!(made >= 12 && summoned >= 6, "{made} conversions, {summoned} permanent summons");
        assert!(of("SPELL_DOMINATION").contains("[ICON_BULLET]The unit you take cannot move or cast on the turn you take it"));
        assert!(of("SPELL_REBUILD_BARNAXUS").contains("[ICON_BULLET]Barnaxus cannot move on the turn he is rebuilt"));
    }

    /// The conditions and amounts of a cast that its written help has to state, since no field
    /// generates them (the entity audit, F1932, F1933, F1936, F1937 and F1941).
    #[test]
    fn written_helps_state_their_amounts_and_conditions() {
        for (spell, text) in [
            ("SPELL_CONVERT_CITY_BASIUM", "The city gains 300 of your culture"),
            ("SPELL_CONSUME_SOUL", "The city loses 1 population[NEWLINE][ICON_BULLET]The city's population must be at least 2"),
            ("SPELL_CREATE_DEN_BEAR", "with no improvement and no mana"),
            ("SPELL_CREATE_DEN_LION", "Needs an adjacent land tile that is not impassable and has no unit or city"),
            ("SPELL_HEALING_SALVE", "The unit must be damaged"),
            ("SPELL_PIRATE_COVE", "The tile must be Coast with no improvement or resource"),
            // The entity audit, F1954 to F1958.
            ("SPELL_BLOOM", "turns to cast. The caster cannot move, attack, or cast meanwhile"),
            ("SPELL_BUY_OUT", "with no moves left this turn"),
            ("SPELL_FEAST", "The city's population must be at least 3"),
            ("SPELL_SACRIFICE_ALTAR", "10 research plus the square of its level"),
            ("SPELL_CRUSH", "about 50% physical damage to all units in a single tile, to a limit of 75% damage"),
            ("SPELL_PILLAR_OF_FIRE", "about 50% fire damage to all units in a single tile, to a limit of 75% damage"),
            ("SPELL_EARTHQUAKE", "26% chance to destroy each improvement"),
            ("SPELL_KIDNAP", "Chance: 1%, plus 8% per 10 points of the caster's attack, at most 96%"),
            ("SPELL_SIRONAS_TOUCH", "Once per turn, by one of your units"),
            ("SPELL_PEACE_SEVEN_PINES", "Can only be used once per game"),
            // The other spells whose rule is in code (tests/audit_spell_help.txt).
            ("SPELL_CALL_BLIZZARD", "Cannot be cast on an Ancient Forest or Sea Ice"),
            ("SPELL_CREW_LONGSHOREMEN", "Requires a free cargo space"),
            ("SPELL_IMPERSONATE_LEADER", "Only in a city of another civilization that the AI controls"),
            ("SPELL_SNOWFALL", "to Snow (3 to 8 turns)"),
            ("SPELL_SNOWFALL_GREATOR", "to Snow (6 to 17 turns)"),
            ("SPELL_ARENA_BATTLE", "Can only be used by Melee units, Recon units, and Slaves"),
            ("SPELL_DISRUPT", "-2 attitude toward you, for its former owner"),
            ("SPELL_PEACE", "Requires a war with another civilization"),
            ("SPELL_PILLAR_OF_FIRE", "21% chance to set a Forest or Jungle on the target tile on fire"),
            ("SPELL_WORLDBREAK", "Target: a city with the Ashen Veil that you have seen"),
            ("SPELL_TAKE_ATHAME_PROMOTION", "Cannot be used by naval units, siege units, or illusions"),
        ] {
            assert!(of(spell).contains(text), "{spell}: {}", of(spell));
        }
        for spell in ["SPELL_CONSUME_SOUL", "SPELL_POTION_OF_RESTORATION", "SPELL_SPELLSTAFF"] {
            assert!(of(spell).contains("[ICON_BULLET]Lets the caster cast again this turn[NEWLINE][ICON_BULLET]Can only be used after the caster has cast this turn[NEWLINE][ICON_BULLET]Cannot be used by temporary summons"), "{spell}: {}", of(spell));
        }
    }

    /// The Delve's caster is an end of its tunnel: its help says which unit casts it, and no line
    /// says that any does.
    #[test]
    fn a_ritual_spell_cast_from_the_selection_names_its_caster_itself() {
        let t = of("SPELL_THE_DELVE");
        assert!(t.contains("Ritual: The Delve, completes[NEWLINE]") && !t.contains("any unit of yours"), "{t}");
        assert!(t.contains("Cast by a land unit on a hill in your borders") && t.contains("Neither hill can already be a tunnel's end"), "{t}");
    }

    /// Area damage on the map passes over the caster's tile; Snowfall's snow and Tsunami's wave say
    /// for themselves what they do there.
    #[test]
    fn area_damage_says_what_happens_on_the_casters_tile() {
        let d = ffh_data::global();
        for s in d.spells.keys().filter(|&s| d.spells[s].damage != 0 && !d.spells[s].battle_only) {
            let t = effects(d, s);
            assert!(t.contains("% damage.[NEWLINE][ICON_BULLET]Does not damage units on the caster's tile"), "{t}");
        }
        for spell in ["SPELL_SNOWFALL", "SPELL_SNOWFALL_GREATOR"] {
            assert!(of(spell).contains("turns land tiles in range, including the caster's, to Snow"), "{}", of(spell));
        }
        let wave = of("SPELL_TSUNAMI");
        for part in ["about 30% cold damage", "limit of 75% damage", "yours included", "26% chance to destroy each improvement", "Does not affect the caster's tile"] {
            assert!(wave.contains(part), "{part}: {wave}");
        }
    }

    /// Vitalize is refused outside its caster's borders (`req_vitalize`): its help says so. So does
    /// that of Pirate Cove, whose own requirement asks for them.
    #[test]
    fn vitalize_names_the_borders_it_needs() {
        let cove = of("SPELL_PIRATE_COVE");
        assert!(cove.contains("[NEWLINE][ICON_BULLET]Can only be cast in your borders"), "{cove}");
        assert!(of("SPELL_VITALIZE").contains(&txt(ffh_data::global(), "TXT_KEY_SPELL_IN_BORDERS_ONLY", &[])));
    }

    /// Bind is refused beside the caster the Familiar is bound to (`Game::familiar_bind_target`).
    #[test]
    fn bind_says_that_the_familiars_own_caster_must_be_away() {
        let t = of("SPELL_BIND_FAMILIAR");
        assert!(t.contains("[NEWLINE][ICON_BULLET]Cannot be used while the caster it is bound to is on its tile"), "{t}");
    }

    #[test]
    fn every_spell_reads_without_placeholders_and_says_something() {
        let d = ffh_data::global();
        for s in d.spells.keys() {
            let e = effects(d, s);
            let name = names::name(d, s);
            assert!(!has_placeholder(&e), "{name}: {e}");
            assert!(!e.starts_with(NEWLINE) && !e.contains("TXT_KEY_"), "{name}: {e}");
            // Every spell has a requirement, an effect or an XML help to show.
            assert!(!e.is_empty(), "{name} says nothing");
        }
    }

    #[test]
    #[ignore]
    fn print_samples() {
        for name in ["SPELL_HASTE", "SPELL_FIREBALL", "SPELL_RAISE_SKELETON", "SPELL_SUMMON_BALOR", "SPELL_RAGING_SEAS", "SPELL_MAELSTROM", "SPELL_DISPEL_MAGIC"] {
            println!("{name}:\n{}\n", of(name));
        }
    }
}

/// The HP a heal of `percent` restores before its healer's bonuses: that share of the rules' base
/// damage (`ENGAGEMENT_HEAL_BASE`), the same whoever heals.
pub(super) fn heal_hp(d: &GameData, percent: i32) -> i32 {
    d.defines.engagement_heal_base.max(0) * percent.max(0) / 100
}

/// The battle line of a spell (bare rule text): its damage, pattern, heal or charm. `cast`: when
/// and by whom a damage spell is cast. `outcome`: a Wonder's outcome, whose charm or heal is cast
/// as the Wonder rolls it (the help's next line says so), not at an ordinary charm's or heal's time.
#[allow(clippy::too_many_arguments)]
fn battle_line(d: &GameData, outcome: bool, cast: &str, damage_type: &Option<DamageType>, power: i32, pattern: Option<AttackPattern>, heal: i32, charm: Option<&BattleCharm>) -> String {
    let what = |p: Option<AttackPattern>| match p {
        None => format!("{}% splash on adjacent units", d.defines.engagement_splash_percent),
        Some(AttackPattern::Single) => "one target".to_string(),
        Some(p) => format!("pattern {}", pattern_mark(p)),
    };
    if let Some(c) = charm {
        let mut parts = Vec::new();
        for (v, name) in [(c.damage, "damage dealt"), (c.taken, "damage taken")] {
            if v != 0 {
                parts.push(format!("{v:+}% {name}"));
            }
        }
        for (v, name) in [(c.accuracy, "accuracy"), (c.evasion, "evasion"), (c.crit, "crit"), (c.speed, "speed")] {
            if v != 0 {
                parts.push(format!("{v:+} {name}"));
            }
        }
        if c.skip > 0 {
            parts.push(format!("each skips its next {} action{}", c.skip, if c.skip == 1 { "" } else { "s" }));
        }
        if parts.is_empty() {
            return "[ICON_BULLET]Battle spell: no effect".to_string();
        }
        let when = if outcome { "" } else { "; cast as the battle opens, at no action (a unit casts one charm or hex at most: its highest tier's; a caster casts none of a lower tier than its damage spell)" };
        let side = if c.enemy { "enemy" } else { "own" };
        let rows = if c.whole_side {
            "side"
        } else if c.rear {
            "rearmost row in use"
        } else {
            "front row"
        };
        return format!("[ICON_BULLET]Battle spell: {side} {rows}, for the battle: {}{when}", parts.join(", "));
    }
    if heal > 0 {
        // Whom it heals is the Heal keyword's reminder (and a sweep's, Sweep's): marked, not restated.
        let sweep = if pattern == Some(AttackPattern::Sweep) { " with [KW=KEYWORD_SWEEP]Sweep[\\KW]" } else { "" };
        let when = if outcome { "" } else { "; cast in place of the caster's damage spell when an ally lacks half of it or more" };
        return format!("[ICON_BULLET]Battle spell: [KW=KEYWORD_HEAL]heals[\\KW] {} HP{sweep}{when}", heal_hp(d, heal));
    }
    let power = if power > 0 { power } else { 100 };
    match damage_type {
        Some(t) => format!("[ICON_BULLET]Battle spell: {cast}; {} damage, power {power}%, {}", display(d, *t), what(pattern)),
        None => format!("[ICON_BULLET]Battle spell: {cast}; power {power}%, {}", what(pattern)),
    }
}
