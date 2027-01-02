//! What a unit does: C++ `CvGameTextMgr::setUnitHelp` for a unit type (`pCity` NULL, no active
//! player) and the `setBasicUnitHelp` it calls, as the static help the page shows beside the unit's
//! name and strategy text.
//!
//! C++ writes the type's help in two modes: the tooltip (`bCivilopediaText` false: the strength and
//! moves line and the requirements) and the Civilopedia's (`bCivilopediaText` true: the speed-ups of
//! leader traits and resources as their own lines, every invisible type it sees, the units that
//! replace it). This is both, without what needs a city or a player (cost, turns, "N left"), and
//! without the units that replace it: the other civilizations' units of its class say nothing of
//! this unit to its player (the build list's, the upgrade's, the unit's tooltip), and each of them
//! says what it replaces.
//! Its order is C++'s, except that the strength and moves line comes first, with the unit combat
//! of C++'s name line (the page shows this text in place of its own numbers), and the XML help comes
//! last (C++ puts it before the requirements).
//!
//! FfH2's unit help says nothing of a few things its rules check or its pedia's panels show; these
//! lines are ffh-play's, marked as such below: the civilization of `PrereqCiv` when the help does
//! not name it, the religion and state religion a unit needs, the coast or landmass its city needs,
//! the spells it can cast as it is
//! created (through its free promotions, or its own with its civilization's or religion's
//! prerequisite), the promotion an equipment is carried as, and the units it upgrades to (the pedia's
//! "Upgrades To" panel).

use ffh_data::*;

use super::{finish, list_help, pattern_mark, req, txt, Arg, NEWLINE};
use crate::names::{and_list, display, or_list};

/// A line of help: `NEWLINE` and the text of `key`.
fn add(d: &GameData, b: &mut String, key: &str, args: &[Arg]) {
    b.push_str(NEWLINE);
    b.push_str(&txt(d, key, args));
}

/// A requirement line: `add` without the warning colour (`super::unwarned`).
fn add_req(d: &GameData, b: &mut String, key: &str, args: &[Arg]) {
    b.push_str(NEWLINE);
    b.push_str(&req(d, key, args));
}

/// A "Requires X" line (C++ `TXT_KEY_UNIT_REQUIRES_STRING`).
fn requires(d: &GameData, b: &mut String, what: &str) {
    add_req(d, b, "TXT_KEY_UNIT_REQUIRES_STRING", &[Arg::S(what)]);
}

/// "Requires " and `what` (C++ `TXT_KEY_REQUIRES` + `setListHelp`, uncoloured), a list as a
/// sentence has it ("A or B", "A, B, and C"); nothing for an empty one.
fn requires_list(d: &GameData, b: &mut String, what: &str) {
    if what.is_empty() {
        return;
    }
    b.push_str(NEWLINE);
    b.push_str(&req(d, "TXT_KEY_REQUIRES", &[]));
    b.push_str(what);
}

/// A group of the unit card's lines ([`sections`]), in the card's order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Section {
    /// What it does in a battle beyond its rows and stats: the levers, first strikes, defensive
    /// strike, withdrawal, combat limit, collateral damage; then the engagement notes.
    Battle,
    /// Its percentage modifiers, targets, bombard rates and typed damage.
    Bonuses,
    /// What it is or can do outside a battle.
    Traits,
    /// Unique unit, what it replaces, its limits.
    Availability,
    /// What it requires to be built.
    Requires,
    /// Its extra cost and what builds it faster.
    Production,
}

impl Section {
    pub const ALL: [Section; 6] = [Section::Battle, Section::Bonuses, Section::Traits, Section::Availability, Section::Requires, Section::Production];

    pub fn key(self) -> &'static str {
        match self {
            Section::Battle => "battle",
            Section::Bonuses => "bonuses",
            Section::Traits => "traits",
            Section::Availability => "availability",
            Section::Requires => "requires",
            Section::Production => "production",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Section::Battle => "In battle",
            Section::Bonuses => "Bonuses",
            Section::Traits => "Traits",
            Section::Availability => "Availability",
            Section::Requires => "Requirements",
            Section::Production => "Production",
        }
    }
}

/// The help of a unit type as [`build`] writes it: the text, the section of each of its parts
/// (`(byte offset, section)` from that offset to the next mark; `None`: a line the card shows by
/// its structure, left out of the sections), the spells of its ability lines and the units of its
/// "Upgrades To" line.
struct Built {
    text: String,
    marks: Vec<(usize, Option<Section>)>,
    abilities: Vec<SpellType>,
    upgrades_to: Vec<UnitType>,
    /// Its builds line as `effects` writes it (bullet removed) and as the card's traits say it.
    builds_line: Option<(String, String)>,
}

/// What unit `u` does (Civ4 markup, lines joined by `[NEWLINE]`): its strength and moves, what it
/// can do, its bonuses, what it requires.
pub fn effects(d: &GameData, u: UnitType) -> String {
    finish(build(d, u).text)
}

/// The unit card's data of unit type `u` ([`effects`]' lines grouped): the spells of its ability
/// lines (each once), the units it upgrades to, and its sections.
pub struct Card {
    pub abilities: Vec<SpellType>,
    pub upgrades_to: Vec<UnitType>,
    /// The non-empty sections in [`Section::ALL`]'s order, each with its lines (one line of
    /// [`effects`] each, its leading `[ICON_BULLET]` removed; the battle section then the lines of
    /// `help::engagement_notes` without its head).
    pub sections: Vec<(Section, Vec<String>)>,
}

/// One line of the help without its leading bullet; `None` for an empty one.
fn card_line(l: &str) -> Option<String> {
    let l = l.strip_prefix("[ICON_BULLET]").unwrap_or(l);
    (!l.trim().is_empty()).then(|| l.to_string())
}

/// Each line of [`effects`] with its section (`None`: left out of the sections), in order.
fn lines(b: &Built) -> Vec<(Option<Section>, String)> {
    let mut out = Vec::new();
    for (k, &(at, sec)) in b.marks.iter().enumerate() {
        let end = b.marks.get(k + 1).map_or(b.text.len(), |m| m.0);
        for l in b.text[at..end].split(NEWLINE) {
            if let Some(l) = card_line(l) {
                out.push((sec, l));
            }
        }
    }
    out
}

/// Line `l` of section `s` as the card writes it: the battle section's without their leading "In
/// battle: " or "In battle, " (the section says it), capitalised; the builds line's short form.
fn card_form(b: &Built, s: Section, l: String) -> String {
    if s == Section::Battle {
        if let Some(rest) = l.strip_prefix("In battle: ").or_else(|| l.strip_prefix("In battle, ")) {
            let mut c = rest.chars();
            return c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect());
        }
    }
    match &b.builds_line {
        Some((line, short)) if s == Section::Traits && *line == l => short.clone(),
        _ => l,
    }
}

/// The unit card's data of unit type `u` ([`Card`]).
pub fn card(d: &GameData, u: UnitType) -> Card {
    let b = build(d, u);
    let mut by: Vec<Vec<String>> = vec![Vec::new(); Section::ALL.len()];
    for (sec, l) in lines(&b) {
        if let Some(s) = sec {
            by[s as usize].push(card_form(&b, s, l));
        }
    }
    // Of the engagement notes, Blitz: first strikes, withdrawal, collateral damage and a combat
    // limit are keywords of its battle sheet (`view::unit_card`).
    for (key, l) in super::engagement_note_lines(d, "UnitType", u.idx()) {
        if key == "TXT_KEY_ENGAGE_HELP_BLITZ" {
            by[Section::Battle as usize].extend(card_line(&l));
        }
    }
    let sections = Section::ALL.iter().zip(by).filter(|(_, l)| !l.is_empty()).map(|(&s, l)| (s, l)).collect();
    Card { abilities: b.abilities, upgrades_to: b.upgrades_to, sections }
}

/// The cities guard type `u` stands in (docs/SIEGES.md), from the data: `a city with a Palisade`,
/// `a city with a Palace`, `a city with a Wall of Stone, Walls, or a Free City Charter` (the
/// buildings whose `guard_unit` it is), `a city with no Palace or wall building` (the default
/// type).
fn guard_of(d: &GameData, u: UnitType) -> String {
    let mut seen_classes: Vec<BuildingClassType> = Vec::new();
    let mut with: Vec<String> = Vec::new();
    for &b in &d.guard_unit_buildings {
        let bi = &d.buildings[b];
        if bi.guard_unit != Some(u) {
            continue;
        }
        // When a class's default building sets `guard_unit` (Palace), every civ's palace inherits
        // it; name the class once ("a Palace") instead of listing every civilization's palace.
        let n = if let Some(cls) = bi.building_class_type {
            let class_default_guard = d.building_classes[cls].default_building_index.is_some_and(|def| d.buildings[def].guard_unit == Some(u));
            let multiple_in_class = d
                .guard_unit_buildings
                .iter()
                .filter(|&&o| d.buildings[o].building_class_type == Some(cls) && d.buildings[o].guard_unit == Some(u))
                .count()
                > 1;
            if class_default_guard && multiple_in_class {
                if seen_classes.contains(&cls) {
                    continue;
                }
                seen_classes.push(cls);
                display(d, cls)
            } else {
                display(d, b)
            }
        } else {
            display(d, b)
        };
        // (A plural name takes no article: Walls, Living Walls.)
        let label = if n.ends_with('s') {
            n.into_owned()
        } else {
            super::with_article(&n)
        };
        if !with.contains(&label) {
            with.push(label);
        }
    }
    let mut out = match with.as_slice() {
        [] => String::new(),
        some => format!("a city with {}", or_list(some)),
    };
    if d.default_guard_unit == Some(u) {
        out = if out.is_empty() { "a city with no Palace or wall building".to_string() } else { format!("{out}, or with no Palace or wall building") };
    }
    if out.is_empty() {
        out = "a city".to_string();
    }
    out
}

/// [`effects`] with its marks, abilities and upgrades ([`Built`]). Every field of the unit is either
/// described here or named as not shown, so that a new field cannot go unnoticed (the build fails
/// until it is listed).
fn build(d: &GameData, u: UnitType) -> Built {
    let UnitInfo {
        base,
        unit_class_type,
        special_unit_type,
        // Read by the rules only (the class a captured unit becomes); C++'s help leaves it out.
        unit_capture_class_type: _,
        unit_combat_type,
        domain_type,
        // AI.
        default_unit_ai_type: _,
        invisible_type,
        see_invisible_types,
        // Read by the rules only; C++'s help leaves them out (an animal says so by its unit combat).
        animal: _,
        food_production: _,
        no_bad_goodies,
        only_defensive,
        no_capture,
        // UI: whether combat is animated.
        quick_combat: _,
        rival_territory,
        military_happiness,
        // Read by the rules only (upkeep, production modifiers); C++'s help leaves them out.
        military_support: _,
        military_production: _,
        // BtS espionage flags, read by the rules only; C++'s help leaves them out.
        spy: _,
        sabotage: _,
        destroy: _,
        steal_plans: _,
        counter_spy,
        found,
        found_outpost,
        golden_age,
        invisible,
        first_strike_immune,
        no_defensive_bonus,
        // Read by the rules only; C++'s help leaves them out.
        ignore_building_defense: _,
        can_move_impassable,
        can_move_all_terrain: _,
        flat_movement_cost,
        ignore_terrain_cost,
        // Read by the rules only; C++'s help leaves them out (no FfH2 unit sets the two prereqs).
        nuke_immune: _,
        prereq_bonuses: _,
        is_prereq_religion: _,
        mech_unit: _,
        suicide,
        line_of_sight: _,
        always_hostile,
        // Read by the rules only; C++'s help leaves it out.
        no_reveal_map: _,
        upgrade_unit_class,
        target_unit_class,
        target_unit_combat,
        defender_unit_class,
        defender_unit_combat,
        flanking_strike_unit_class,
        // AI.
        unit_ai_type: _,
        not_unit_ai_type: _,
        builds,
        religion_spreads,
        corporation_spreads,
        terrain_passable_tech,
        feature_passable_tech,
        great_peoples,
        buildings,
        force_buildings,
        holy_city,
        religion_type,
        state_religion,
        prereq_religion,
        // Read by the rules only (FfH2 has no corporations); C++'s help leaves it out.
        prereq_corporation: _,
        prereq_building,
        prereq_and_tech,
        prereq_and_techs,
        prereq_and_bonus,
        prereq_or_bonuses,
        production_traits,
        // AI.
        flavor_value: _,
        ai_weight: _,
        // The cost line, which needs a player (`getProductionNeeded`), is left out: read here for
        // whether it can be trained at all (-1: never).
        production_cost,
        // Read by the rules only (hurrying, advanced start).
        hurry_cost_modifier: _,
        advanced_start_cost: _,
        advanced_start_cost_increase: _,
        // The landmass (a ship: the water) its city needs.
        min_area_size,
        moves,
        air_range,
        // Read by the rules only; C++'s help leaves them out.
        air_unit_cap: _,
        drop_range,
        nuke_range,
        work_rate,
        worker,
        base_discover,
        discover_multiplier,
        base_hurry,
        hurry_multiplier,
        base_trade,
        trade_multiplier,
        great_work_culture,
        espionage_points,
        terrain_impassable,
        feature_impassable,
        strength,
        combat_limit,
        air_combat,
        // Read by the rules only (air combat, experience); C++'s help leaves them out.
        air_combat_limit: _,
        xp_value_attack: _,
        xp_value_defense: _,
        first_strikes,
        chance_first_strikes,
        interception_probability,
        evasion_probability,
        withdrawal_probability,
        collateral_damage,
        collateral_damage_limit,
        collateral_damage_max_units,
        city_attack_modifier,
        city_defense_modifier,
        animal_combat_modifier,
        hills_attack_modifier,
        hills_defense_modifier,
        // Read by the rules only; C++'s help leaves them out.
        terrain_native: _,
        feature_native: _,
        terrain_attack_modifier,
        terrain_defense_modifier,
        feature_attack_modifier,
        feature_defense_modifier,
        unit_class_attack_modifier,
        unit_class_defense_modifier,
        unit_combat_modifier,
        unit_combat_collateral_immune,
        domain_modifier,
        bonus_production_modifier,
        bomb_rate,
        bombard_rate,
        special_cargo,
        // Read by the rules only (C++'s help names the special cargo only).
        domain_cargo: _,
        cargo_space,
        // Read by the rules only (drafting, garrison culture); C++'s help leaves them out.
        conscription_value: _,
        culture_garrison_value: _,
        extra_cost,
        // Score and AI.
        asset_value: _,
        power_value: _,
        // The names given to the units made (great people): not what the type does.
        unit_names: _,
        free_promotions,
        leader_promotion,
        leader_experience,
        abandon,
        // FfH2's help leaves it out.
        auto_raze,
        // The lists of what upgrades into what leave the unit out: its own card has nothing to say.
        disable_upgrade_to: _,
        free_xp,
        immortal,
        immune_to_defensive_strike,
        // Read by the rules only; FfH2's help leaves it out.
        never_obsolete: _,
        no_war_weariness,
        strength_defense,
        defensive_strike_chance,
        defensive_strike_damage,
        // Read by the rules only; FfH2's help leaves it out.
        duration_from_combat: _,
        enslavement_chance,
        free_promotion_pick,
        gold_from_combat,
        double_lane_raids,
        never_intercepted,
        min_level,
        // Read by the rules only; FfH2's help leaves it out.
        miscast_chance: _,
        modify_global_counter,
        diplo_vote_type,
        equipment_promotion,
        prereq_alignment,
        prereq_building_class,
        prereq_civ,
        prereq_civic,
        prereq_project,
        prereq_global_counter,
        promotion_from_combat,
        // Read by the rules (the unit's place in its line, for conversions: Python
        // `getUnholyVersion`) and the AI; FfH2's help leaves it out.
        tier: _,
        unit_convert_from_combat,
        unit_convert_from_combat_chance,
        unit_create_from_combat,
        unit_create_from_combat_chance,
        upgrade_civ,
        weapon_tier,
        withdrawl_prob_defensive,
        // Python callbacks: C++ shows only the XML help for them.
        py_post_combat_lost: _,
        py_post_combat_won: _,
        damage_type_attack,
        bonus_affinity,
        // AI.
        ai_block_explore: _,
        ai_block_perm_defense: _,
        ai_block_patrol: _,
        // This game's own land battles (docs/ENGAGEMENTS.md, docs/UNIT_STATS.md): its stat sheet
        // is a line below; its rows and rank preference are the battle screens' (and the unit card's).
        stats,
        large: _,
        engage_rows,
        engage_row_order: _,
        engage_patterns,
        damage_vs,
        resist_vs,
        damage_vs_large,
        damage_vs_guards,
        armor,
        death_burst,
        gate_charge,
        no_upkeep,
        armor_piercing,
        pursuit,
        heal_percent,
        target_preference,
        pass_percent,
        engage_first_pass,
        bombard_range,
        bombard_besieges,
        magic,
        kit,
        attack_damage_type,
        no_rest_on_water,
        no_experience,
        no_promotions,
        calling,
        city_guard,
        heal_building_class,
        // The client's lists leave the unit out (`view::data`, `hidden`).
        unobtainable: _,
    } = &d.units[u];
    let class = *unit_class_type;
    let mut b = String::new();
    // The section of what follows (the unit card's groups, `card`): every line belongs to the
    // last mark before it; `None` is a line the card shows by its structure.
    let mut marks: Vec<(usize, Option<Section>)> = vec![(0, None)];
    macro_rules! mark {
        ($s:expr) => {
            marks.push((b.len(), $s))
        };
    }
    let (battle, bonuses, traits, availability, requires_sec, production) =
        (Some(Section::Battle), Some(Section::Bonuses), Some(Section::Traits), Some(Section::Availability), Some(Section::Requires), Some(Section::Production));
    let mut abilities: Vec<SpellType> = Vec::new();
    let mut upgrades_to: Vec<UnitType> = Vec::new();
    let mut builds_line: Option<(String, String)> = None;

    // ---- The strength (ships) and moves line (C++ `setBasicUnitHelp` without `bCivilopediaText`) ----
    if *domain_type == Some(DomainType::DOMAIN_AIR) {
        if *air_combat > 0 {
            b.push_str(&format!("{air_combat}[ICON_STRENGTH], "));
        }
    } else if *strength > 0 || *strength_defense > 0 {
        // A ship's strength, and its defence when it differs (land units have none: their stat
        // sheet follows; docs/UNIT_STATS.md).
        if strength_defense == strength {
            b.push_str(&format!("{strength}[ICON_STRENGTH], "));
        } else {
            b.push_str(&format!("{strength}/{strength_defense}[ICON_STRENGTH], "));
        }
    }
    b.push_str(&format!("{moves}[ICON_MOVES]"));
    if *air_range > 0 {
        b.push_str(", ");
        b.push_str(&txt(d, "TXT_KEY_UNIT_AIR_RANGE", &[Arg::N(*air_range)]));
    }
    // The unit combat C++'s name line shows after the name, " (Melee)".
    if let Some(uc) = unit_combat_type {
        b.push_str(&format!(" ({})", display(d, *uc)));
    }

    // ---- This game's own: its stat sheet in a land battle (docs/UNIT_STATS.md) ----
    if let Some(sheet) = stats {
        let parts: Vec<String> = StatType::ALL.iter().map(|&s| format!("{} {}", super::promotion::stat_name(s), sheet[s.idx()])).collect();
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: {}", parts.join(", ")));
    }
    // ---- This game's own battle levers (docs/UNIT_ROLES.md) ----
    if let Some(rows) = engage_rows {
        for (i, (r, p)) in rows.iter().zip(engage_patterns.iter()).enumerate() {
            if r.kind != ActionKind::None && *p != AttackPattern::Single {
                b.push_str(NEWLINE);
                b.push_str(&format!("[ICON_BULLET]In battle, {} row: {} {}", ["front", "middle", "rear"][i], r.kind.token().to_lowercase(), p.token().to_lowercase()));
            }
        }
    }
    mark!(battle);
    super::promotion::lever_lines(&mut b, d, damage_vs, resist_vs, *armor, *armor_piercing, *pursuit);
    if *death_burst > 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Killed in battle: {death_burst} fire damage to every enemy in the front row"));
    }
    super::promotion::magic_lines(&mut b, d, magic);
    super::promotion::kit_lines(&mut b, kit);
    if let Some(dt) = attack_damage_type {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: its physical attack deals {} damage (the target's resistance to it cuts the attack)", display(d, *dt).to_lowercase()));
    }
    // ---- This game's sea (docs/NAVAL.md, 3.1 and 3.4): range and wear ----
    mark!(traits);
    let animal_unit = d.units[u].animal;
    if *domain_type == Some(DomainType::DOMAIN_SEA) && !animal_unit {
        let df = &d.defines;
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]At sea out of range of a port: -{}% HP per turn, no healing", df.sea_attrition_percent));
        if *strength > 0 || *strength_defense > 0 {
            b.push_str(NEWLINE);
            b.push_str(&format!(
                "[ICON_BULLET]Wear after {} turns outside a port: -{}% strength per turn (at most -{}%)",
                df.sea_wear_free_turns, df.sea_wear_percent, df.sea_wear_max_percent
            ));
        }
    }
    if *no_rest_on_water {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Cannot end a turn over water: at the end of the turn it lands on the nearest land tile");
    }
    // (The Adventurer and the Manes keep the XP they earn for the unit they become.)
    let career = match (*no_experience, *no_promotions) {
        (true, true) => "Gains no XP and can't learn promotions",
        (true, false) => "Gains no XP",
        (false, true) => "Can't learn promotions until it upgrades",
        (false, false) => "",
    };
    if !career.is_empty() {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]{career}"));
    }
    if *calling {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Its first upgrade is free and needs no technology or building");
    }
    if *city_guard > 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET][KW=KEYWORD_GUARD]Guard[\\KW] of {}", guard_of(d, u)));
    }
    if let Some(k) = heal_building_class {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Heals only in a city of its team with {}", super::with_article(&display(d, *k))));
    }
    mark!(battle);
    if *damage_vs_large != 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: {damage_vs_large:+}% damage to large units"));
    }
    if *damage_vs_guards != 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: {damage_vs_guards:+}% damage to city guards"));
    }
    if let Some(h) = heal_percent {
        // (The card's attack table has the amount.)
        mark!(None);
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: heals {} HP", super::spell::heal_hp(d, *h)));
        mark!(battle);
    }
    // The great-person cards' keys (docs/CARDS.md, section 2).
    if let Some((k, p)) = engage_first_pass {
        let pattern = if *p == AttackPattern::Single { String::new() } else { format!(" {}", pattern_mark(*p)) };
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle, the first pass: {}{pattern} from any row, in place of its row's action", k.token().to_lowercase()));
    }
    mark!(bonuses);
    if *bombard_range > 1 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Bombards a city up to {bombard_range} tiles away (one its team has revealed)"));
    }
    if *bombard_besieges {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]A city it bombards counts as besieged until the city's next turn");
    }
    mark!(battle);
    if !target_preference.is_empty() {
        let names: Vec<String> = target_preference.iter().map(|&c| display(d, c).to_string()).collect();
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: attacks {} first", and_list(&names)));
    }
    // Its damage by pass (`pass_percent`): pass 1, pass 2, pass 3 and later.
    if pass_percent.iter().any(|&p| p != 100) {
        let [p1, p2, p3] = *pass_percent;
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: damage {p1}% in pass 1, {p2}% in pass 2, {p3}% from pass 3"));
    }

    // ---- setUnitHelp: unique unit, limited unit ----
    mark!(availability);
    let default = class.and_then(|c| d.unit_classes[c].default_unit_index);
    let civ_unit = |civ: CivilizationType| class.and_then(|c| d.civilizations[civ].civilization_units(c, default));
    // C++ quirk: FfH calls a class unique when more than 19 civilizations (of FfH2's 23) cannot
    // have it, and then names the civilizations whose unit of the class this is.
    let unique = d.civilizations.keys().filter(|&c| civ_unit(c).is_none()).count() > 19;
    // The civilizations it belongs to (for its spells below). C++ also names the setup's "Random"
    // civilization (the High Priest of Winter's), which never leads a player: left out.
    let random = opt_from_i32::<CivilizationType>(d.defines.random_civilization);
    let mut civs: Vec<CivilizationType> = Vec::new();
    if unique || default.is_some_and(|x| x != u) {
        // (Not those `PrereqCiv` keeps from training it: the Demagog's class is open to eleven others.)
        let fields = |c: CivilizationType| civ_unit(c) == Some(u) && Some(c) != random && prereq_civ.is_none_or(|p| p == c);
        for c in d.civilizations.keys().filter(|&c| fields(c)) {
            add(d, &mut b, "TXT_KEY_UNIQUE_UNIT", &[Arg::S(&display(d, c))]);
            civs.push(c);
        }
        // (A unit no civilization fields, the Polar Bear, replaces nothing.)
        if let Some(x) = default.filter(|_| !unique && !civs.is_empty()) {
            add(d, &mut b, "TXT_KEY_REPLACES_UNIT", &[Arg::S(&display(d, x))]);
        }
    }
    // ffh-play's: `PrereqCiv` (CvCity::canTrain) when the lines above do not name it (the class
    // is open to every civilization: the Angel, the Priest of Winter, two barbarian units).
    if let Some(c) = prereq_civ.filter(|c| !civs.contains(c)) {
        add(d, &mut b, "TXT_KEY_UNIQUE_UNIT", &[Arg::S(&display(d, c))]);
        civs.push(c);
    }
    if let Some(c) = class {
        let ci = &d.unit_classes[c];
        // Without a city: how many are allowed (with one: how many are left).
        if ci.max_global_instances != -1 {
            add(d, &mut b, "TXT_KEY_UNIT_WORLD_UNIT_ALLOWED", &[Arg::N(ci.max_global_instances)]);
        }
        if ci.max_team_instances != -1 {
            add(d, &mut b, "TXT_KEY_UNIT_TEAM_UNIT_ALLOWED", &[Arg::N(ci.max_team_instances)]);
        }
        // (Of a class nobody trains or upgrades to, the Lich's, there is no price: its spell stops at the limit.)
        let priced = || d.units.keys().any(|x| (d.units[x].unit_class_type == Some(c) && d.units[x].production_cost > 0) || d.units[x].upgrade_unit_class[c]);
        if ffh_core::utils::is_soft_limited_unit_class(d, c) && priced() {
            // This game: the national limit is a price (docs/PORTING.md, "Changes from FFH2").
            add(d, &mut b, "TXT_KEY_UNIT_NATIONAL_UNIT_PRICED", &[Arg::N(ci.max_player_instances), Arg::N(d.defines.national_unit_over_limit_cost_percent)]);
        } else if ci.max_player_instances != -1 {
            add(d, &mut b, "TXT_KEY_UNIT_NATIONAL_UNIT_ALLOWED", &[Arg::N(ci.max_player_instances)]);
        }
        if ci.instance_cost_modifier != 0 {
            add(d, &mut b, "TXT_KEY_UNIT_INSTANCE_COST_MOD", &[Arg::N(ci.instance_cost_modifier)]);
        }
    }

    // ---- setBasicUnitHelp ----
    mark!(traits);
    if *golden_age {
        add(d, &mut b, "TXT_KEY_UNIT_GOLDEN_AGE", &[]);
    }
    if *leader_experience > 0 {
        if d.defines.warlord_extra_experience_per_unit_percent == 0 {
            add(d, &mut b, "TXT_KEY_UNIT_LEADER", &[Arg::N(*leader_experience)]);
        } else {
            add(d, &mut b, "TXT_KEY_UNIT_LEADER_EXPERIENCE", &[Arg::N(*leader_experience)]);
        }
    }
    if let Some(p) = leader_promotion {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]{}", txt(d, "TXT_KEY_PROMOTION_WHEN_LEADING", &[])));
        // C++ `parsePromotionHelp(.., L"\n   ")`: the promotion's lines, indented.
        for l in super::promotion::effects(d, *p).split(NEWLINE).filter(|l| !l.is_empty()) {
            b.push_str(&format!("{NEWLINE}[SPACE][SPACE][SPACE]{l}"));
        }
    }
    if *base_discover > 0 || *discover_multiplier > 0 {
        // `unit_get_discover_research`, as at Normal speed (`unit_discover_percent` 100).
        if *discover_multiplier > 0 {
            add(d, &mut b, "TXT_KEY_UNIT_DISCOVER_TECH_POPULATION", &[Arg::N(*base_discover), Arg::N(*discover_multiplier)]);
        } else {
            add(d, &mut b, "TXT_KEY_UNIT_DISCOVER_TECH", &[Arg::N(*base_discover)]);
        }
    }
    if *base_hurry > 0 || *hurry_multiplier > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_HURRY_PRODUCTION", &[]);
    }
    if *base_trade > 0 || *trade_multiplier > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_TRADE_MISSION", &[]);
    }
    // C++ scales these two by the game speed's `getUnitGreatWorkPercent`, unknown before the game:
    // as at Normal speed (100%), as the text says.
    if *great_work_culture > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_GREAT_WORK", &[Arg::N(*great_work_culture)]);
    }
    if *espionage_points > 0 {
        add(
            d,
            &mut b,
            "TXT_KEY_UNIT_ESPIONAGE_MISSION",
            &[Arg::N(*espionage_points)],
        );
    }
    let start = |key: &str| format!("{NEWLINE}{}", txt(d, key, &[]));
    let religions: Vec<String> = religion_spreads.iter_enumerated().filter(|(_, &n)| n > 0).map(|(r, _)| display(d, r).into_owned()).collect();
    list_help(&mut b, &start("TXT_KEY_UNIT_CAN_SPREAD"), &religions);
    let corporations: Vec<String> = corporation_spreads.iter_enumerated().filter(|(_, &n)| n > 0).map(|(c, _)| display(d, c).into_owned()).collect();
    list_help(&mut b, &start("TXT_KEY_UNIT_CAN_EXPAND"), &corporations);
    let specialists: Vec<String> = great_peoples.iter_enumerated().filter(|(_, &x)| x).map(|(s, _)| display(d, s).into_owned()).collect();
    if !specialists.is_empty() {
        b.push_str(&format!("{}{}", start("TXT_KEY_UNIT_CAN_JOIN"), or_list(&specialists)));
    }
    // (Not an equipment: the wonder it was taken from has used up its world limit, and the item is put
    // back by its Drop spell.)
    let constructs: Vec<String> = d.buildings.keys().filter(|&bl| equipment_promotion.is_none() && (buildings[bl] || force_buildings[bl])).map(|bl| display(d, bl).into_owned()).collect();
    list_help(&mut b, &start("TXT_KEY_UNIT_CAN_CONSTRUCT"), &constructs);
    if *cargo_space > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_CARGO_SPACE", &[Arg::N(*cargo_space)]);
        if let Some(su) = special_cargo {
            b.push_str(&txt(d, "TXT_KEY_UNIT_CARRIES", &[Arg::S(&display(d, *su))]));
        }
    }
    let until = |what: &str, tech: Option<TechType>| match tech {
        None => what.to_string(),
        Some(t) => txt(d, "TXT_KEY_TERRAIN_UNTIL_TECH", &[Arg::S(what), Arg::S(&display(d, t))]),
    };
    let mut cannot_enter: Vec<String> = terrain_impassable.iter_enumerated().filter(|(_, &x)| x).map(|(t, _)| until(&display(d, t), terrain_passable_tech[t])).collect();
    // C++ reads `getTerrainPassableTech` with the feature's index here (a slip that would name the
    // wrong tech): the feature's own `getFeaturePassableTech`.
    cannot_enter.extend(feature_impassable.iter_enumerated().filter(|(_, &x)| x).map(|(f, _)| until(&display(d, f), feature_passable_tech[f])));
    list_help(&mut b, &format!("{} ", start("TXT_KEY_UNIT_CANNOT_ENTER")), &cannot_enter);
    // `unit_can_move_into`: a ship enters them in its own team's borders (the Work Boat, to the Whales).
    if !cannot_enter.is_empty() && *domain_type == Some(DomainType::DOMAIN_SEA) {
        b.push_str(" outside your borders");
    }
    if *invisible {
        add(d, &mut b, "TXT_KEY_UNIT_INVISIBLE_ALL", &[]);
    } else if invisible_type.is_some() {
        add(d, &mut b, "TXT_KEY_UNIT_INVISIBLE_MOST", &[]);
    }
    // Every type it sees, as the Civilopedia lists them (the tooltip skips its own invisible type).
    for &i in see_invisible_types {
        add(d, &mut b, "TXT_KEY_UNIT_SEE_INVISIBLE", &[Arg::S(&display(d, i))]);
    }
    for (has, key) in [
        (*can_move_impassable, "TXT_KEY_UNIT_CAN_MOVE_IMPASSABLE"),
        (*no_bad_goodies, "TXT_KEY_UNIT_NO_BAD_GOODIES"),
        (*never_intercepted, "TXT_KEY_UNIT_NEVER_INTERCEPTED"),
        (*double_lane_raids, "TXT_KEY_UNIT_DOUBLE_LANE_RAIDS"),
        (*always_hostile, "TXT_KEY_UNIT_ALWAYS_HOSTILE"),
        (*only_defensive, "TXT_KEY_UNIT_ONLY_DEFENSIVE"),
        (*no_capture, "TXT_KEY_UNIT_CANNOT_CAPTURE"),
        (!*military_happiness, "TXT_KEY_UNIT_CANNOT_PROTECT_CITY"),
        (*rival_territory, "TXT_KEY_UNIT_EXPLORE_RIVAL"),
        (*found, "TXT_KEY_UNIT_FOUND_CITY"),
    ] {
        if has {
            add(d, &mut b, key, &[]);
        }
    }
    // This game's outposts (docs/NAVAL.md, 9.2).
    if *found_outpost || *found {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Can found an outpost: on another landmass than the capital's, next to the ocean.");
    }
    // Trade (docs/TRADE.md, 3.2): the Caravan.
    if d.ty::<UnitType>("UNIT_CARAVAN") == Some(u) {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Establishes a [KW=KEYWORD_ROUTE]route[\\KW] from the city of yours it stands in, to a destination you choose. Can't be given orders afterwards.");
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]No upkeep. Not an army unit.");
    }
    // The builds: all of them in a word when it has more than three quarters.
    let my_builds: Vec<String> = builds.iter_enumerated().filter(|(_, &x)| x).map(|(x, _)| display(d, x).into_owned()).collect();
    if my_builds.len() > d.builds.len() * 3 / 4 {
        add(d, &mut b, "TXT_KEY_UNIT_IMPROVE_PLOTS", &[]);
    } else if !my_builds.is_empty() {
        let at = b.len();
        list_help(&mut b, &format!("{} ", start("TXT_KEY_UNIT_CAN")), &my_builds);
        // The card's form: "Can build: Fishing Boats, ..." (each without its "Build").
        let short: Vec<&str> = my_builds.iter().map(|x| ["Build an ", "Build a ", "Build "].iter().find_map(|p| x.strip_prefix(p)).unwrap_or(x)).collect();
        builds_line = card_line(b[at..].trim_start_matches(NEWLINE)).map(|l| (l, format!("Can build: {}", short.join(", "))));
    }
    // This game's (docs/WORKS.md): a worker's work rate, what it adds to a build a turn (a worker
    // or a unit that builds routes).
    if *work_rate > 0 && (*worker || builds.iter_enumerated().any(|(x, &on)| on && d.builds[x].route.is_some())) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Work rate: {work_rate} per turn"));
    }
    if *nuke_range != -1 {
        add(d, &mut b, "TXT_KEY_UNIT_CAN_NUKE", &[]);
    }
    if *counter_spy {
        add(d, &mut b, "TXT_KEY_UNIT_EXPOSE_SPIES", &[]);
    }
    mark!(battle);
    if first_strikes + chance_first_strikes > 0 {
        if *chance_first_strikes == 0 {
            if *first_strikes == 1 {
                add(d, &mut b, "TXT_KEY_UNIT_ONE_FIRST_STRIKE", &[]);
            } else {
                add(d, &mut b, "TXT_KEY_UNIT_NUM_FIRST_STRIKES", &[Arg::N(*first_strikes)]);
            }
        } else {
            add(
                d,
                &mut b,
                "TXT_KEY_UNIT_FIRST_STRIKE_CHANCES",
                &[Arg::N(*first_strikes), Arg::N(first_strikes + chance_first_strikes)],
            );
        }
    }
    if *first_strike_immune {
        // In a land battle a first strike is speed and immunity to them does nothing
        // (docs/ENGAGEMENTS.md): the card of a type with a stat sheet leaves the line out.
        if stats.is_some() {
            mark!(None);
        }
        add(d, &mut b, "TXT_KEY_UNIT_IMMUNE_FIRST_STRIKES", &[]);
        mark!(battle);
    }
    // FfH.
    if *defensive_strike_chance > 0 {
        add(
            d,
            &mut b,
            "TXT_KEY_UNIT_DEFENSIVE_STRIKE",
            &[Arg::N(*defensive_strike_chance), Arg::N(*defensive_strike_damage)],
        );
    }
    if *immune_to_defensive_strike {
        add(d, &mut b, "TXT_KEY_PROMOTION_IMMUNE_TO_DEFENSIVE_STRIKE_PEDIA", &[]);
    }
    mark!(traits);
    for (has, key) in [
        (*no_defensive_bonus, "TXT_KEY_UNIT_NO_DEFENSE_BONUSES"),
        (*flat_movement_cost, "TXT_KEY_UNIT_FLAT_MOVEMENT"),
        (*ignore_terrain_cost, "TXT_KEY_UNIT_IGNORE_TERRAIN"),
    ] {
        if has {
            add(d, &mut b, key, &[]);
        }
    }
    for (n, key, sec) in [
        (*interception_probability, "TXT_KEY_UNIT_INTERCEPT_AIRCRAFT", traits),
        (*evasion_probability, "TXT_KEY_UNIT_EVADE_INTERCEPTION", traits),
        // Two chances: attacking and defending (`unit_get_withdrawl_prob_defensive`).
        (*withdrawal_probability, "TXT_KEY_UNIT_WITHDRAWL_PROBABILITY", battle),
        (*withdrawl_prob_defensive, "TXT_KEY_UNIT_WITHDRAWL_PROBABILITY_DEFENSIVE", battle),
    ] {
        if n > 0 {
            mark!(sec);
            add(d, &mut b, key, &[Arg::N(n)]);
        }
    }
    mark!(battle);
    let hp = d.defines.max_hit_points.max(1);
    if *combat_limit < hp && d.units[u].attack_rating() > 0 && !*only_defensive {
        add(d, &mut b, "TXT_KEY_UNIT_COMBAT_LIMIT", &[Arg::N(100 * combat_limit / hp)]);
    }
    if *collateral_damage > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_COLLATERAL_DAMAGE", &[Arg::N(100 * collateral_damage_limit / hp)]);
    }
    // A missile (`engage_missile_strike`): one hit, its collateral damage, and it is gone.
    if *suicide {
        add(d, &mut b, "TXT_KEY_UNIT_MISSILE_STRIKE", &[Arg::N(*collateral_damage_max_units)]);
    }
    for (uc, &n) in unit_combat_collateral_immune.iter_enumerated() {
        if n != 0 {
            add(d, &mut b, "TXT_KEY_UNIT_COLLATERAL_IMMUNE", &[Arg::S(&display(d, uc))]);
        }
    }
    mark!(bonuses);
    // A modifier for attack and defence: one "Strength" line when they are equal, else each.
    let strength_or_each = |b: &mut String, attack: i32, defense: i32, both: &str, att: &str, def: &str, what: &str, defense_first: bool| {
        if attack == defense {
            if attack != 0 {
                add(d, b, both, &[Arg::N(attack), Arg::S(what)]);
            }
            return;
        }
        let mut lines = [(attack, att), (defense, def)];
        if defense_first {
            lines.swap(0, 1);
        }
        for (n, key) in lines {
            if n != 0 {
                add(d, b, key, &[Arg::N(n), Arg::S(what)]);
            }
        }
    };
    strength_or_each(
        &mut b,
        *city_attack_modifier,
        *city_defense_modifier,
        "TXT_KEY_UNIT_CITY_STRENGTH_MOD",
        "TXT_KEY_UNIT_CITY_ATTACK_MOD",
        "TXT_KEY_UNIT_CITY_DEFENSE_MOD",
        "",
        false,
    );
    if *animal_combat_modifier != 0 {
        add(d, &mut b, "TXT_KEY_UNIT_ANIMAL_COMBAT_MOD", &[Arg::N(*animal_combat_modifier)]);
    }
    if *drop_range > 0 {
        mark!(traits);
        add(d, &mut b, "TXT_KEY_UNIT_PARADROP_RANGE", &[Arg::N(*drop_range)]);
        mark!(bonuses);
    }
    strength_or_each(
        &mut b,
        *hills_attack_modifier,
        *hills_defense_modifier,
        "TXT_KEY_UNIT_HILLS_STRENGTH",
        "TXT_KEY_UNIT_HILLS_ATTACK",
        "TXT_KEY_UNIT_HILLS_DEFENSE",
        "",
        false,
    );
    let terrain_keys = (
        "TXT_KEY_UNIT_STRENGTH",
        "TXT_KEY_UNIT_ATTACK",
        "TXT_KEY_UNIT_DEFENSE",
    );
    // C++ writes the defence before the attack for terrains and features.
    for t in d.terrains.keys() {
        strength_or_each(&mut b, terrain_attack_modifier[t], terrain_defense_modifier[t], terrain_keys.0, terrain_keys.1, terrain_keys.2, &display(d, t), true);
    }
    // C++ names the terrain of the feature's index in the "Strength" line (a slip that would name
    // the wrong place): the feature.
    for f in d.features.keys() {
        strength_or_each(&mut b, feature_attack_modifier[f], feature_defense_modifier[f], terrain_keys.0, terrain_keys.1, terrain_keys.2, &display(d, f), true);
    }
    for c in d.unit_classes.keys() {
        strength_or_each(
            &mut b,
            unit_class_attack_modifier[c],
            unit_class_defense_modifier[c],
            "TXT_KEY_UNIT_MOD_VS_TYPE",
            "TXT_KEY_UNIT_ATTACK_MOD_VS_CLASS",
            "TXT_KEY_UNIT_DEFENSE_MOD_VS_CLASS",
            &display(d, c),
            false,
        );
    }
    for (uc, &n) in unit_combat_modifier.iter_enumerated() {
        if n != 0 {
            add(d, &mut b, "TXT_KEY_UNIT_MOD_VS_TYPE", &[Arg::N(n), Arg::S(&display(d, uc))]);
        }
    }
    for (dom, &n) in domain_modifier.iter_enumerated() {
        if n != 0 {
            add(d, &mut b, "TXT_KEY_UNIT_MOD_VS_TYPE_NO_LINK", &[Arg::N(n), Arg::S(&display(d, dom))]);
        }
    }
    // The classes and unit combats it attacks or defends first, and flanks.
    let class_list = |of: &IdxVec<UnitClassType, bool>| -> Vec<String> { d.unit_classes.keys().filter(|&c| of[c]).map(|c| display(d, c).into_owned()).collect() };
    let combat_list = |of: &IdxVec<UnitCombatType, bool>| -> Vec<String> { d.unit_combats.keys().filter(|&c| of[c]).map(|c| display(d, c).into_owned()).collect() };
    let flanks: Vec<String> = d.unit_classes.keys().filter(|&c| flanking_strike_unit_class[c] > 0).map(|c| display(d, c).into_owned()).collect();
    for (names, key) in [
        (class_list(target_unit_class), "TXT_KEY_UNIT_TARGETS_UNIT_FIRST"),
        (class_list(defender_unit_class), "TXT_KEY_UNIT_DEFENDS_UNIT_FIRST"),
        (combat_list(target_unit_combat), "TXT_KEY_UNIT_TARGETS_UNIT_FIRST"),
        (combat_list(defender_unit_combat), "TXT_KEY_UNIT_DEFENDS_UNIT_FIRST"),
        (flanks, "TXT_KEY_UNIT_FLANKING_STRIKES"),
    ] {
        if !names.is_empty() {
            add(d, &mut b, key, &[Arg::S(&and_list(&names))]);
        }
    }
    let city_damage = d.defines.max_city_defense_damage.max(1);
    if *bomb_rate > 0 {
        add(
            d,
            &mut b,
            "TXT_KEY_UNIT_BOMB_RATE",
            &[Arg::N(bomb_rate * 100 / city_damage)],
        );
    }
    if *bombard_rate > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_BOMBARD_RATE", &[Arg::N(*bombard_rate), Arg::N(d.defines.siege_bombard_floor_percent)]);
    }
    mark!(None);
    mark!(battle);
    let role = |p: PromotionType| matches!(d.promotions[p].training, Some(Training::Role(_)));
    for (p, _) in free_promotions.iter_enumerated().filter(|&(p, &x)| x && role(p)) {
        b.push_str(&format!("{NEWLINE}[ICON_BULLET]Role: {}. {}", display(d, p), crate::names::text(d, &d.promotions[p].base.help)));
    }
    mark!(None);
    let promotions: Vec<String> = free_promotions.iter_enumerated().filter(|&(p, &x)| x && !role(p)).map(|(p, _)| display(d, p).into_owned()).collect();
    list_help(&mut b, &start("TXT_KEY_UNIT_STARTS_WITH"), &promotions);
    mark!(production);
    if *gate_charge > 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Planar Gate: {gate_charge} charge"));
    }
    if *no_upkeep {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]No upkeep");
    }
    if *extra_cost != 0 {
        add(d, &mut b, "TXT_KEY_UNIT_EXTRA_COST", &[Arg::N(*extra_cost)]);
    }
    // The Civilopedia's: the leader traits that build it faster.
    for (t, &n) in production_traits.iter_enumerated() {
        if n == 100 {
            add(d, &mut b, "TXT_KEY_DOUBLE_SPEED_TRAIT", &[Arg::S(&display(d, t))]);
        } else if n != 0 {
            add(d, &mut b, "TXT_KEY_PRODUCTION_MODIFIER_TRAIT", &[Arg::N(n), Arg::S(&display(d, t))]);
        }
    }
    // FfH.
    mark!(bonuses);
    for (dt, &n) in damage_type_attack.iter_enumerated() {
        if n != 0 && stats.is_none() {
            // A ship's typed points add to its attack and defence: in strength, as the ship is shown.
            b.push_str(&format!("{NEWLINE}[ICON_BULLET]{} Strength ({})", super::promotion::ship_strength(n), display(d, dt)));
        } else if n != 0 {
            add(d, &mut b, "TXT_KEY_DAMAGE_TYPE_COMBAT", &[Arg::N(n), Arg::S(&display(d, dt))]);
        }
    }
    // One line per value, naming its resources (the Djinn has an affinity for every mana).
    let mut affinities: Vec<(i32, Vec<String>)> = Vec::new();
    for (bonus, &n) in bonus_affinity.iter_enumerated() {
        if n == 0 {
            continue;
        }
        let name = display(d, bonus).into_owned();
        match affinities.iter_mut().find(|(x, _)| *x == n) {
            Some((_, names)) => names.push(name),
            None => affinities.push((n, vec![name])),
        }
    }
    for (n, names) in affinities {
        add(d, &mut b, "TXT_KEY_BONUS_AFFINITY", &[Arg::N(n), Arg::S(&and_list(&names))]);
    }
    mark!(requires_sec);
    if *min_level > 0 {
        add(d, &mut b, "TXT_KEY_UNIT_CANT_BUILD", &[]);
        add(d, &mut b, "TXT_KEY_UNIT_MIN_LEVEL", &[Arg::N(*min_level)]);
    }
    mark!(traits);
    // A pick only opens a career slot before level 2 or 3 (`training_options`): nothing to a unit
    // upgraded from a level past both.
    if *free_promotion_pick > 0 && *min_level < 3 {
        add(d, &mut b, "TXT_KEY_UNIT_FREE_PROMOTION_PICK", &[Arg::N(*free_promotion_pick)]);
    }
    if *gold_from_combat != 0 {
        add(d, &mut b, "TXT_KEY_UNIT_GOLD_FROM_COMBAT", &[Arg::N(*gold_from_combat)]);
    }
    if *modify_global_counter != 0 {
        add(d, &mut b, "TXT_KEY_MESSAGE_MODIFY_GLOBAL_COUNTER", &[Arg::N(*modify_global_counter)]);
    }
    if let Some(x) = unit_convert_from_combat {
        add(
            d,
            &mut b,
            "TXT_KEY_UNIT_CONVERT_FROM_COMBAT",
            &[Arg::N(*unit_convert_from_combat_chance), Arg::S(&display(d, *x))],
        );
    }
    if let Some(x) = unit_create_from_combat {
        add(
            d,
            &mut b,
            "TXT_KEY_UNIT_CREATE_FROM_COMBAT",
            &[Arg::N(*unit_create_from_combat_chance), Arg::S(&display(d, *x))],
        );
    }
    if *enslavement_chance != 0 {
        add(d, &mut b, "TXT_KEY_UNIT_ENSLAVEMENT_CHANCE", &[Arg::N(*enslavement_chance)]);
    }
    if let Some(p) = promotion_from_combat {
        add(
            d,
            &mut b,
            "TXT_KEY_UNIT_PROMOTION_FROM_COMBAT",
            &[Arg::S(&display(d, *p))],
        );
    }
    if *weapon_tier > 0 {
        // C++ quirk: the line break comes first, so a tier above 3 (none in FfH2) leaves an empty line.
        b.push_str(NEWLINE);
        match weapon_tier {
            1 => b.push_str(&txt(d, "TXT_KEY_UNIT_WEAPON_TIER_1", &[])),
            2 => b.push_str(&txt(d, "TXT_KEY_UNIT_WEAPON_TIER_2", &[])),
            3 => b.push_str(&txt(d, "TXT_KEY_UNIT_WEAPON_TIER_3", &[])),
            _ => {}
        }
    }
    if *immortal {
        add(d, &mut b, "TXT_KEY_PROMOTION_IMMORTAL_PEDIA", &[]);
    }
    // ffh-play's: whether it is one of the units its Channeling's experience is for
    // (`unit_get_spell_caster_xp`; TXT_KEY_PROMOTION_SPELL_CASTER_XP says how much).
    if *free_xp {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Gains experience over time while it has Channeling, Potency, or Unholy Taint");
    }
    if *no_war_weariness {
        add(d, &mut b, "TXT_KEY_UNIT_NO_WAR_WEARINESS", &[]);
    }
    if let Some(v) = diplo_vote_type {
        add(d, &mut b, "TXT_KEY_UNIT_DIPLO_VOTE_TYPE", &[Arg::S(&display(d, *v))]);
    }
    if *abandon {
        add(d, &mut b, "TXT_KEY_UNIT_ABANDON", &[]);
    }
    // `unit_set_xy`: the feature goes whoever owns the tile, the improvement only in a full war.
    if *auto_raze {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Destroys the forest, jungle, or other feature of each tile it enters, your own included, and the improvement on the land of an enemy at war (not in a [KW=KEYWORD_RAID_WAR]raid war[\\KW])");
        // `unit_do_turn`: only the barbarians' (the Horsemen, which nobody trains).
        if *production_cost < 0 {
            b.push_str(NEWLINE);
            b.push_str("[ICON_BULLET]While barbarian, razes any barbarian city it starts its turn in, including one it has just captured");
        }
    }
    // Its own spells: those of the unit or its class, without a civilization or religion
    // prerequisite (C++ checks the two independently; no FfH2 spell has both).
    mark!(None);
    let ability = |b: &mut String, abilities: &mut Vec<SpellType>, s: SpellType| {
        add(d, b, "TXT_KEY_UNIT_SPELL_ABILITY", &[Arg::S(&display(d, s))]);
        if !abilities.contains(&s) {
            abilities.push(s);
        }
    };
    let of_class = |s: &SpellInfo| s.unit_class_prereq.is_some() && s.unit_class_prereq == class;
    let listed = |s: &SpellInfo| s.civilization_prereq.is_none() && s.religion_prereq.is_none() && (s.unit_prereq == Some(u) || of_class(s));
    for s in d.spells.keys() {
        let si = &d.spells[s];
        if si.civilization_prereq.is_none() && si.religion_prereq.is_none() {
            if si.unit_prereq == Some(u) {
                ability(&mut b, &mut abilities, s);
            }
            if of_class(si) {
                ability(&mut b, &mut abilities, s);
            }
        }
    }
    // ffh-play's: the other spells a new unit of this type can cast (CvUnit::canCast's checks of the
    // caster): through its free promotions, or its own with a prerequisite civilization (one it
    // belongs to) or religion (its own). What the spell needs of the place, the player and the
    // game is the spell's help.
    let has = |p: Option<PromotionType>| p.is_none_or(|p| free_promotions[p]);
    // A battle-only spell (Fireball) only for a type whose battle rows cast spells (a unit that
    // knows a battle spell through its free promotions casts it in place of its attacks).
    let rows = d.engage_rows(u);
    let knows = d.engage_damage_spell(u, |p| free_promotions[p], *religion_type).is_some() && d.unit_stat(u, StatType::Magic) > 0;
    let rows = if knows { rows_with_battle_spell(rows) } else { rows };
    let casts_in_battle = rows.iter().any(|r| r.kind == ActionKind::Spell);
    // A unit without spell actions casts its innate spell once (docs/ENGAGEMENTS.md, "Battle spells").
    let innate = ffh_core::engagement::stats::innate_spell_of(d, u, |p| free_promotions[p], *religion_type, &rows);
    let mut auras: Vec<SpellType> = Vec::new();
    for s in d.spells.keys() {
        let si = &d.spells[s];
        let tied = si.promotion_prereq1.is_some_and(|p| free_promotions[p]) || si.unit_prereq == Some(u) || of_class(si);
        let caster = has(si.promotion_prereq1)
            && has(si.promotion_prereq2)
            && si.unit_prereq.is_none_or(|x| x == u)
            && si.unit_class_prereq.is_none_or(|c| Some(c) == class)
            && si.unit_combat_prereq.is_none_or(|c| Some(c) == *unit_combat_type)
            && si.civilization_prereq.is_none_or(|c| civs.contains(&c))
            && si.religion_prereq.is_none_or(|r| Some(r) == *religion_type)
            // An equipment casts only the spells of its class.
            && (equipment_promotion.is_none() || of_class(si))
            && (!si.battle_only || casts_in_battle || innate == Some(s))
            // No unit casts a Wonder-only spell (`SpellRefusal::WonderOnly`), and Barnaxus does not
            // rebuild himself (`req_rebuild_barnaxus`), though he starts with his own pieces.
            && !si.wonder_outcome
            && !(si.base.type_ == "SPELL_REBUILD_BARNAXUS" && base.type_ == "UNIT_BARNAXUS")
            // Acheron is Held from birth (`ev_unit_built`): he never casts.
            && base.type_ != "UNIT_ACHERON";
        if tied && caster && !listed(si) {
            // An aura is never cast: its own line below.
            if si.aura {
                auras.push(s);
            } else {
                ability(&mut b, &mut abilities, s);
            }
        }
    }
    mark!(traits);
    for s in auras {
        b.push_str(NEWLINE);
        b.push_str(&super::promotion::aura_line(d, s));
    }
    // ffh-play's: what an equipment is when a unit carries it.
    if let Some(p) = equipment_promotion {
        b.push_str(NEWLINE);
        b.push_str(&super::fill("[ICON_BULLET]Equipment: carried as the [LINK=literal]%s1[\\LINK] promotion", &[Arg::S(&display(d, *p))]));
    }
    // ffh-play's: the units it upgrades to (FfH2's pedia panel "Upgrades To"), none for a world unit,
    // not those that cannot be upgraded to. As `unit_get_upgrade_city` reads each class: its
    // `upgrade_civ`'s own unit; else that of the civilizations it belongs to, when they agree (the
    // Doviello's Champion, the Battlemaster, cannot be upgraded to); else the class's default unit.
    mark!(None);
    if !class.is_some_and(|c| d.unit_classes[c].max_global_instances != -1) {
        let line_of = |civ: Option<CivilizationType>| -> Vec<UnitType> {
            upgrade_unit_class
                .iter_enumerated()
                .filter(|(_, &x)| x)
                .filter_map(|(c, _)| civ.map_or(d.unit_classes[c].default_unit_index, |v| d.civ_unit(v, c)))
                .filter(|&x| !d.units[x].disable_upgrade_to)
                .collect()
        };
        upgrades_to = if upgrade_civ.is_some() {
            line_of(*upgrade_civ)
        } else {
            let lines: Vec<Vec<UnitType>> = civs.iter().map(|&c| line_of(Some(c))).collect();
            match lines.first() {
                Some(first) if lines.iter().all(|l| l == first) => first.clone(),
                _ => line_of(None),
            }
        };
        let upgrades: Vec<String> = upgrades_to.iter().map(|&x| display(d, x).into_owned()).collect();
        if !upgrades.is_empty() {
            b.push_str(&format!("{NEWLINE}[ICON_BULLET]{}: {}", txt(d, "TXT_KEY_PEDIA_UPGRADES_TO", &[]), upgrades.join(", ")));
        }
    }

    // ---- setUnitHelp: what it requires (without a city, all of it) ----
    mark!(requires_sec);
    if let Some(r) = holy_city {
        // `%F1` is the religion's font icon: its name stands in for it.
        add_req(d, &mut b, "TXT_KEY_UNIT_REQUIRES_HOLY_CITY", &[Arg::S(&display(d, *r))]);
    }
    if let Some(su) = special_unit_type {
        let projects: Vec<String> = d.projects.keys().filter(|&p| d.projects[p].everyone_special_unit == Some(*su)).map(|p| display(d, p).into_owned()).collect();
        requires_list(d, &mut b, &or_list(&projects));
    }
    if *nuke_range != -1 {
        let mut allow: Vec<String> = d.projects.keys().filter(|&p| d.projects[p].allows_nukes).map(|p| display(d, p).into_owned()).collect();
        allow.extend(d.buildings.keys().filter(|&bl| d.buildings[bl].allows_nukes).map(|bl| display(d, bl).into_owned()));
        requires_list(d, &mut b, &or_list(&allow));
    }
    if let Some(bl) = prereq_building {
        requires(d, &mut b, &display(d, *bl));
    }
    // FfH.
    if let Some(bc) = prereq_building_class {
        // The building of the civilizations it belongs to, when they agree (the Luchuirp's Training
        // Yard is the Sculptor's Studio); else the class.
        let own = civs.first().and_then(|&c| d.civ_building(c, *bc)).filter(|&x| civs.iter().all(|&c| d.civ_building(c, *bc) == Some(x)));
        let name = match own {
            Some(x) => display(d, x),
            None => display(d, *bc),
        };
        requires(d, &mut b, &name);
    }
    if let Some(a) = prereq_alignment {
        add_req(d, &mut b, "TXT_KEY_UNIT_PREREQ_ALIGNMENT", &[Arg::S(&display(d, *a))]);
    }
    if let Some(c) = prereq_civic {
        requires(d, &mut b, &display(d, *c));
    }
    if let Some(p) = prereq_project {
        requires(d, &mut b, &display(d, *p));
    }
    if *prereq_global_counter != 0 {
        add_req(
            d,
            &mut b,
            "TXT_KEY_UNIT_PREREQ_GLOBAL_COUNTER",
            &[Arg::N(*prereq_global_counter)],
        );
    }
    // ffh-play's: the religion of the city (CvPlot::canTrain) and the player's state religion
    // (CvPlayer::canTrain); FfH2's pedia shows the first in its "Requires" panel.
    if let Some(r) = prereq_religion {
        requires(d, &mut b, &display(d, *r));
    }
    if let Some(r) = state_religion {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_TECH_PREREQ_RELIGION", &[Arg::S(&display(d, *r))]));
    }
    if let Some(t) = prereq_and_tech {
        // (The Homunculus Vats are a Wonder and its building of one name: said once.)
        let tech = display(d, *t);
        if !prereq_building.is_some_and(|bl| display(d, bl) == tech) {
            requires(d, &mut b, &tech);
        }
    }
    let techs: Vec<String> = prereq_and_techs.iter().map(|&t| display(d, t).into_owned()).collect();
    requires_list(d, &mut b, &and_list(&techs));
    if let Some(bonus) = prereq_and_bonus {
        requires(d, &mut b, &display(d, *bonus));
    }
    let bonuses: Vec<String> = prereq_or_bonuses.iter().map(|&x| display(d, x).into_owned()).collect();
    requires_list(d, &mut b, &or_list(&bonuses));

    // ffh-play's: where its city must be (CvPlot::canTrain), as the building help says it. A unit
    // nobody trains (a summoned ship) needs no city.
    if *production_cost >= 0 {
        if *domain_type == Some(DomainType::DOMAIN_SEA) {
            b.push_str(&format!("{NEWLINE}Requires a coastal city"));
            if *min_area_size > 0 {
                b.push_str(&format!(" (water of at least {min_area_size} tiles)"));
            }
        } else if *min_area_size > 0 {
            b.push_str(&format!("{NEWLINE}Requires a landmass of at least {min_area_size} tiles"));
        }
    }

    // The resources that speed it up, as the Civilopedia writes them (the tooltip puts them after
    // its cost line).
    mark!(production);
    for (bonus, &n) in bonus_production_modifier.iter_enumerated() {
        if n == 0 {
            continue;
        }
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]");
        b.push_str(&if n == 100 {
            // BtS's English leaves the link open: closed here.
            txt(d, "TXT_KEY_UNIT_DOUBLE_SPEED", &[Arg::S(&display(d, bonus))])
        } else {
            txt(d, "TXT_KEY_UNIT_BUILDS_FASTER", &[Arg::N(n), Arg::S(&display(d, bonus))])
        });
    }
    // The live unit card includes the battle section. Use the same battle
    // prefixes as card_form so situational abilities also appear on the map.
    let help = crate::names::text(d, &base.help);
    if !base.help.is_empty() && help != base.help && !help.trim().is_empty() {
        for line in help.split(NEWLINE) {
            mark!(if line.starts_with("In battle, ") || line.starts_with("In battle: ") { battle } else { traits });
            b.push_str(NEWLINE);
            b.push_str(line);
        }
    }
    Built { text: b, marks, abilities, upgrades_to, builds_line }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn help(name: &str) -> String {
        let d = ffh_data::global();
        effects(d, d.t::<UnitType>(name))
    }

    /// Whether help `h` holds each of `parts`, reading `[SPACE]` as a space.
    fn has(h: &str, parts: &[&str]) {
        let h = h.replace("[SPACE]", " ");
        for part in parts {
            assert!(h.contains(part), "{part:?} missing from: {h}");
        }
    }

    /// The written help and the requirements repeat no generated line (the entity audit, F1851).
    #[test]
    fn no_unit_says_a_line_twice() {
        let d = ffh_data::global();
        for u in d.units.keys() {
            let h = effects(d, u);
            let mut seen: Vec<&str> = Vec::new();
            for line in h.split(NEWLINE) {
                let line = line.trim().trim_start_matches("[ICON_BULLET]").trim_end_matches('.');
                assert!(line.is_empty() || !seen.contains(&line), "{}: {line:?} twice in {h}", d.type_name(u));
                seen.push(line);
            }
        }
        for name in ["UNIT_MASKER", "UNIT_POWDER_CHARGE"] {
            has(&help(name), &["[ICON_BULLET]Cannot attack"]);
        }
        has(&help("UNIT_HOMUNCULUS"), &["Requires Homunculus Vats"]);
    }

    #[test]
    fn melee_units_say_their_battle_numbers_and_bonuses() {
        let w = help("UNIT_WARRIOR");
        assert!(w.starts_with("1[ICON_MOVES] (Melee Units)"), "{w}");
        has(&w, &["[ICON_BULLET]+25% City Defense", "[ICON_BULLET]Unit can use Bronze weapons.", "Upgrades To: ", "Axeman"]);
        assert!(!w.contains("Replaced by"), "{w}");
        let a = help("UNIT_AXEMAN");
        assert!(a.starts_with("1[ICON_MOVES] (Melee Units)"), "{a}");
        assert!(a.contains("Attack 40") && !a.contains("[ICON_STRENGTH]"), "{a}");
        has(&a, &["[ICON_BULLET]+10% City Attack", "[ICON_BULLET]Unit can use Bronze, Iron and Mithril weapons.", "Requires Bronze Working", "Requires Training Yard"]);
        let c = help("UNIT_CHAMPION");
        has(&c, &["[ICON_BULLET]+25% vs. [LINK=literal]Melee Units[\\LINK]", "Requires Iron Working"]);
        let archer = help("UNIT_ARCHER");
        assert!(archer.starts_with("1[ICON_MOVES] (Archery Units)"), "{archer}");
    }

    #[test]
    fn slaves_scouts_and_great_people_say_what_they_can_do() {
        // A Slave builds as a Worker does (docs/EMPIRE.md, section 5).
        let w = help("UNIT_SLAVE");
        assert!(w.starts_with("2[ICON_MOVES]"), "{w}");
        // (With no mana node among the builds, a worker's builds are most of them: one line.)
        has(&w, &["[ICON_BULLET]Can Improve Tiles", "[ICON_BULLET]No military happiness"]);
        let worker = help("UNIT_WORKER");
        assert!(worker.contains("[ICON_BULLET]Can Improve Tiles"), "{worker}");
        // Their work rates (docs/WORKS.md).
        for (u, rate) in [("UNIT_WORKER", 100), ("UNIT_MUD_GOLEM", 150), ("UNIT_WORKBOAT", 100), ("UNIT_SLAVE", 50), ("UNIT_PIONEER", 300)] {
            let t = help(u);
            assert!(t.contains(&format!("[ICON_BULLET]Work rate: {rate} per turn")), "{u}: {t}");
            assert!(!t.contains("crew"), "{u}: {t}");
        }
        assert!(help("UNIT_WORKBOAT").contains("Fishing Boats"), "{}", help("UNIT_WORKBOAT"));
        assert!(help("UNIT_MUD_GOLEM").starts_with("0/2[ICON_STRENGTH]"), "{}", help("UNIT_MUD_GOLEM"));
        assert!(!help("UNIT_ADEPT").contains("Work rate"), "{}", help("UNIT_ADEPT"));
        let s = help("UNIT_SCOUT");
        assert!(s.starts_with("2[ICON_MOVES] (Recon Units)"), "{s}");
        has(&s, &["[ICON_BULLET]Better Results from Tribal Villages", "Upgrades To: "]);
        let p = help("UNIT_PROPHET");
        has(
            &p,
            &[
                "[ICON_BULLET]Can Start a Golden Age",
                "[ICON_BULLET]Can add 1000 [ICON_RESEARCH], plus 2 per population of your team, to a technology at Normal speed (consumes the unit)",
                "[ICON_BULLET]Can Join City as ",
                "[ICON_BULLET]Can Construct ",
                "[ICON_BULLET]Cannot attack",
            ],
        );
        let settler = help("UNIT_SETTLER");
        has(&settler, &["[ICON_BULLET]Can Found a New City", "production speed for"]);
    }

    /// The culture of a Great Work is the Normal speed's, and the line says so (the entity audit,
    /// F1756).
    #[test]
    fn a_great_work_names_its_game_speed() {
        for (u, line) in [
            ("UNIT_ARTIST", "Can Create a Great Work (+4000[ICON_CULTURE] at Normal speed, consumes the unit)"),
            ("UNIT_DISCIPLE_THE_ORDER", "Can Create a Great Work (+20[ICON_CULTURE] at Normal speed, consumes the unit)"),
        ] {
            has(&help(u), &[line]);
        }
    }

    /// Acheron is Held from the moment he is trained: his page promises no ability, and his
    /// strategy says that he stays (the entity audit, F1755). Another dragon's page names both.
    #[test]
    fn acheron_is_promised_no_ability() {
        let d = ffh_data::global();
        let breath = display(d, d.t::<SpellType>("SPELL_BREATH_FIRE"));
        let roar = display(d, d.t::<SpellType>("SPELL_ROAR"));
        let (acheron, abashi) = (help("UNIT_ACHERON"), help("UNIT_ABASHI"));
        for s in [&breath, &roar] {
            assert!(!acheron.contains(&**s), "{s}: {acheron}");
            assert!(abashi.contains(&**s), "{s}: {abashi}");
        }
        let strategy = crate::names::text(d, "TXT_KEY_UNIT_ACHERON_STRATEGY");
        assert!(strategy.contains("never leaves the city"), "{strategy}");
        assert_eq!(d.units[d.t::<UnitType>("UNIT_ACHERON")].base.strategy, "TXT_KEY_UNIT_ACHERON_STRATEGY");
    }

    /// The battle lines say this game's rules: a bombard wounds the guards and soldiers, a type's
    /// withdrawal chance is one side's, a missile strikes once and is gone, and a defensive strike
    /// is reduced by the attacker's defense and level.
    #[test]
    fn battle_lines_say_the_formation_rules() {
        let d = ffh_data::global();
        let notes = |n: &str| super::super::engagement_notes(d, "UnitType", d.t::<UnitType>(n).idx()).unwrap_or_default();
        has(&help("UNIT_CATAPULT"), &["[ICON_BULLET]Can bombard a city: 15% damage to each guard, and half as much to each soldier (never below 50% HP)"]);
        for n in ["UNIT_HORSEMAN", "UNIT_PRIVATEER"] {
            let t = help(n);
            assert!(t.contains("Can Withdraw from Combat when attacking (") && !t.contains("when attacked"), "{t}");
        }
        let loki = help("UNIT_LOKI");
        assert!(loki.contains("Can Withdraw from Combat when attacked outside a city (100% Chance)"), "{loki}");
        assert!(notes("UNIT_LOKI").contains("while defending outside a city") || notes("UNIT_LOKI").contains("or a defender"), "{}", notes("UNIT_LOKI"));
        assert!(notes("UNIT_HORSEMAN").contains("while attacking") && !notes("UNIT_HORSEMAN").contains("defender"), "{}", notes("UNIT_HORSEMAN"));
        assert_eq!(notes("UNIT_BLACK_WIND"), "", "a ship fights no formation battle");
        assert!(notes("UNIT_CATAPULT").contains("splashes its hits:"));
        // A row's attack pattern takes the place of the splash (the audit's F1410).
        for n in ["UNIT_BERSERKER", "UNIT_BRUJAH", "UNIT_CIRCLE_OF_URD", "UNIT_CLOCKWORK_GOLEM", "UNIT_SERAPH"] {
            assert!(notes(n).contains("splashes its hits from rows without an attack pattern:"), "{n}: {}", notes(n));
        }
        for n in ["UNIT_METEOR", "UNIT_FIREBALL"] {
            let t = help(n);
            assert!(t.contains("strikes one defender once, then deals collateral damage to up to 4 defenders on the tile, and is destroyed. Bombarding a city also destroys it"), "{t}");
            assert!(!notes(n).contains("splashes its hits"), "{}", notes(n));
        }
        let archer = &d.units[d.t::<UnitType>("UNIT_ARCHER")];
        let strike = format!("Defensive Strike: {}% chance to deal about {}% damage to a unit attacking this stack, reduced by 1% per 5 Defense and 1% per level", archer.defensive_strike_chance, archer.defensive_strike_damage);
        assert!(archer.defensive_strike_chance > 0 && help("UNIT_ARCHER").contains(&strike), "{}", help("UNIT_ARCHER"));
        let drill = super::super::promotion::effects(d, d.t::<PromotionType>("PROMOTION_DRILL1"));
        assert!(drill.contains("Defensive Strike chance, +") && drill.contains("% Defensive Strike damage"), "{drill}");
    }

    #[test]
    fn heroes_ships_and_casters_say_their_ffh_abilities() {
        let d = ffh_data::global();
        let donal = help("UNIT_DONAL");
        has(&donal, &["Unique Unit for", "Bannor", "[ICON_BULLET]World Unit (", "[ICON_BULLET]Starts with ", "Hero", "Requires Fanaticism"]);
        // The spells of its free promotions (Spirit II: Hope; Recruiter: Recruit).
        has(&donal, &[&format!("[LINK=literal]{}[\\LINK] ability", display(d, d.t::<SpellType>("SPELL_HOPE")))]);
        // A ship's typed attack is in strength, as the ship is; a land unit's in points.
        let dirge = help("UNIT_SAILORS_DIRGE");
        assert!(dirge.contains("8[ICON_STRENGTH]") && dirge.contains("[ICON_BULLET]+1 Strength (Death)") && !dirge.contains("Death attack"), "{dirge}");
        assert!(help("UNIT_ASSASSIN").contains("[ICON_BULLET]+10 Poison attack and defense"), "{}", help("UNIT_ASSASSIN"));
        let galley = help("UNIT_GALLEY");
        assert!(galley.starts_with("5[ICON_STRENGTH], 3[ICON_MOVES] (Naval Units)"), "{galley}");
        // Range at sea replaces the Galley's ocean ban (docs/NAVAL.md, 3.1).
        assert!(!galley.contains("Cannot Enter Ocean"), "{galley}");
        let barge = help("UNIT_ARCANE_BARGE");
        // Its own Fireball (the missile; Fire II's battle Fireball is not a ship's), once.
        let fireball = format!("[LINK=literal]{}[\\LINK] ability", display(d, d.t::<SpellType>("SPELL_FIREBALL_BARGE")));
        has(&barge, &["[ICON_BULLET]Cargo Space: 1", &fireball, "Requires Astronomy", "Requires Sorcery"]);
        assert_eq!(barge.matches(&fireball).count(), 1, "{barge}");
        assert!(help("UNIT_SON_OF_THE_INFERNO").contains(&fireball), "{}", help("UNIT_SON_OF_THE_INFERNO"));
        let adept = help("UNIT_ADEPT");
        has(&adept, &["[ICON_BULLET]Unit starts with +1 free promotion(s)", "Upgrades To: Mage", "Requires Knowledge of the Ether"]);
        // Its Channeling gives it experience each turn; a Vampire's does not (F1613).
        has(&adept, &["[ICON_BULLET]Gains experience over time while it has Channeling, Potency, or Unholy Taint"]);
        assert!(!help("UNIT_VAMPIRE").contains("experience over time"), "{}", help("UNIT_VAMPIRE"));
        has(&help("UNIT_IMMORTAL"), &["[ICON_BULLET]When killed: returns to your capital at 25% HP, at most once per turn"]);
        // The Malakim's Summon Sand Lion is not every mage's.
        let sand_lion = format!("[LINK=literal]{}[\\LINK] ability", display(d, d.t::<SpellType>("SPELL_SUMMON_SAND_LION")));
        assert!(!help("UNIT_MAGE").contains(&sand_lion), "{}", help("UNIT_MAGE"));
        let archmage = help("UNIT_ARCHMAGE");
        has(&archmage, &["[ICON_BULLET]Unit cannot be built", "[ICON_BULLET]Must be upgraded from a unit of level 6 or higher"]);
        // A priest: its religion's spells only, and what it requires.
        let priest = help("UNIT_PRIEST_OF_LEAVES");
        let leaves = display(d, d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES"));
        has(&priest, &[&format!("Requires {leaves}"), &format!("Requires: {leaves} state religion"), &format!("[LINK=literal]{}[\\LINK] ability", display(d, d.t::<SpellType>("SPELL_BLOOM")))]);
        assert!(!priest.contains(&format!("[LINK=literal]{}[\\LINK] ability", display(d, d.t::<SpellType>("SPELL_BLESS")))), "{priest}");
        has(&help("UNIT_DRUID"), &["Requires Neutral alignment"]);
        has(&help("EQUIPMENT_ATHAME"), &["[ICON_BULLET]Equipment: carried as the "]);
        // A unique unit of one civilization (not of the setup's "Random" one), and the
        // `PrereqCiv` of a class open to all.
        let winter = help("UNIT_HIGH_PRIEST_OF_WINTER");
        let illians = display(d, d.t::<CivilizationType>("CIVILIZATION_ILLIANS"));
        assert_eq!(winter.matches("Unique Unit for").count(), 1, "{winter}");
        has(&winter, &[&format!("Unique Unit for [LINK=literal]{illians}[\\LINK]")]);
        let hand = display(d, d.t::<ProjectType>("PROJECT_THE_WHITE_HAND"));
        has(&help("UNIT_PRIEST_OF_WINTER"), &[&format!("Unique Unit for [LINK=literal]{illians}[\\LINK]"), &format!("Requires {hand}"), "(3 Allowed)"]);
    }

    /// A unit's help lists nothing the rules refuse it: a wonder for an item to construct, a
    /// Wonder-only spell, an aura as an ability, Barnaxus's own rebuilding.
    #[test]
    fn units_do_not_list_what_they_cannot_do() {
        let d = ffh_data::global();
        for u in d.units.keys().filter(|&u| d.units[u].equipment_promotion.is_some()) {
            assert!(!effects(d, u).contains("Can Construct"), "{}", effects(d, u));
        }
        for u in d.units.keys() {
            for s in card(d, u).abilities {
                let si = &d.spells[s];
                assert!(!si.wonder_outcome && !si.aura, "{}: {}", d.units[u].base.type_, si.base.type_);
            }
        }
        let loki = help("UNIT_LOKI");
        assert!(!loki.contains("Dance of Blades"), "{loki}");
        let barnaxus = card(d, d.t::<UnitType>("UNIT_BARNAXUS"));
        assert!(!barnaxus.abilities.contains(&d.t::<SpellType>("SPELL_REBUILD_BARNAXUS")), "{:?}", barnaxus.abilities);
        // Losha's Haste is an aura, on her card among the traits.
        let losha = card(d, d.t::<UnitType>("UNIT_LOSHA"));
        let aura = "[KW=KEYWORD_AURA]Aura[\\KW]: Haste (gives Hasted)";
        assert!(section_of(&losha, Section::Traits).iter().any(|l| l == aura), "{:?}", losha.sections);
        assert!(losha.abilities.contains(&d.t::<SpellType>("SPELL_RAISE_SKELETON")), "{:?}", losha.abilities);
    }

    /// "Upgrades To" follows the unit's own civilization, as the rule does.
    #[test]
    fn upgrades_are_those_of_the_units_own_line() {
        let d = ffh_data::global();
        let cases: &[(&str, &[&str])] = &[
            ("UNIT_SONS_OF_ASENA", &["UNIT_CHARIOT"]),
            ("UNIT_BEASTMAN", &[]),
            ("UNIT_GOBLIN", &["UNIT_WOLF_RIDER"]),
            ("UNIT_LIZARDMAN", &["UNIT_LIZARDMAN_RANGER", "UNIT_LIZARDMAN_ASSASSIN"]),
            ("UNIT_CENTAUR", &["UNIT_CENTAUR_ARCHER", "UNIT_CENTAUR_CHARGER"]),
        ];
        for &(u, want) in cases {
            let mut got: Vec<&str> = card(d, d.t::<UnitType>(u)).upgrades_to.iter().map(|&x| d.units[x].base.type_.as_str()).collect();
            let mut want = want.to_vec();
            got.sort_unstable();
            want.sort_unstable();
            assert_eq!(got, want, "{u}");
        }
    }

    /// The availability and building lines name what the unit's own civilizations have.
    #[test]
    fn availability_names_only_what_holds() {
        for u in ["UNIT_LICH", "UNIT_SHADE", "UNIT_IRA"] {
            let h = help(u);
            assert!(h.contains("(4 Allowed)") && !h.contains("at the normal cost"), "{h}");
        }
        assert!(help("UNIT_BEASTMASTER").contains("National Unit: 4 at the normal cost"), "{}", help("UNIT_BEASTMASTER"));
        for u in ["UNIT_POLAR_BEAR", "UNIT_DECIUS", "UNIT_SPIDERKIN", "UNIT_GOBLIN_SCORPION_CLAN"] {
            assert!(!help(u).contains("Replaces ["), "{}", help(u));
        }
        assert!(help("UNIT_SONS_OF_ASENA").contains("Replaces ["), "{}", help("UNIT_SONS_OF_ASENA"));
        for u in ["UNIT_DEMAGOG", "UNIT_FLAGBEARER"] {
            let h = help(u);
            assert_eq!(h.matches("Unique Unit for").count(), 1, "{h}");
            has(&h, &["Unique Unit for [LINK=literal]Bannor"]);
        }
        for (u, building) in [
            ("UNIT_CLOCKWORK_GOLEM", "BUILDING_SCULPTORS_STUDIO"),
            ("UNIT_BONE_GOLEM", "BUILDING_SCULPTORS_STUDIO"),
            ("UNIT_NULLSTONE_GOLEM", "BUILDING_SCULPTORS_STUDIO"),
            ("UNIT_MIMIC", "BUILDING_ARENA"),
            ("UNIT_BOARDING_PARTY", "BUILDING_HARBOR_LANUN"),
            ("UNIT_SWORDSMAN", "BUILDING_TRAINING_YARD"),
        ] {
            let d = ffh_data::global();
            has(&help(u), &[&format!("Requires {}", display(d, d.t::<BuildingType>(building)))]);
        }
    }

    /// A unit that razes the tiles it enters says so, in its help and on its card; no other does.
    #[test]
    fn units_that_raze_the_tiles_they_enter_say_so() {
        let d = ffh_data::global();
        const LINE: &str = "Destroys the forest, jungle, or other feature of each tile it enters, your own included";
        for u in d.units.keys() {
            let razes = d.units[u].auto_raze;
            let name = &d.units[u].base.type_;
            assert_eq!(effects(d, u).contains(LINE), razes, "{name}");
            assert_eq!(section_of(&card(d, u), Section::Traits).iter().any(|l| l.starts_with(LINE)), razes, "{name}");
        }
        assert!(d.units[d.t::<UnitType>("UNIT_WAR_MACHINE")].auto_raze);
        // The barbarians' Horsemen also raze the barbarian city they start a turn in (F1431).
        const CITY: &str = "While barbarian, razes any barbarian city it starts its turn in, including one it has just captured";
        for (u, says) in [("UNIT_ARS", true), ("UNIT_BUBOES", true), ("UNIT_STEPHANOS", true), ("UNIT_YERSINIA", true), ("UNIT_WAR_MACHINE", false), ("UNIT_WARRIOR", false)] {
            assert_eq!(help(u).contains(CITY), says, "{u}");
        }
    }

    /// A unit with a small discovery (the Savant) says how much research it adds, not that it
    /// discovers the tech (the audit's F1402).
    #[test]
    fn a_discovery_says_the_research_it_adds() {
        has(&help("UNIT_DISCIPLE_THE_ASHEN_VEIL"), &["[ICON_BULLET]Can add 15 [ICON_RESEARCH] to a technology at Normal speed (consumes the unit)"]);
        has(&help("UNIT_SCIENTIST"), &["[ICON_BULLET]Can add 1500 [ICON_RESEARCH], plus 3 per population of your team, to a technology at Normal speed (consumes the unit)"]);
    }

    /// Where a unit's city must be: a landmass for the Airship, the coast for a ship, nothing for
    /// one nobody trains (the audit's F1446).
    #[test]
    fn units_say_where_their_city_must_be() {
        let d = ffh_data::global();
        let airship = help("UNIT_AIRSHIP");
        assert!(airship.contains("Requires a landmass of at least 20 tiles") && !airship.contains("coastal"), "{airship}");
        assert!(section_of(&card(d, d.t::<UnitType>("UNIT_AIRSHIP")), Section::Requires).iter().any(|l| l.contains("landmass of at least 20 tiles")));
        has(&help("UNIT_GALLEY"), &["Requires a coastal city (water of at least 20 tiles)"]);
        let boat = help("UNIT_WORKBOAT");
        assert!(boat.contains("Requires a coastal city") && !boat.contains("water of at least"), "{boat}");
        for u in ["UNIT_KRAKEN", "UNIT_WARRIOR"] {
            let h = help(u);
            assert!(!h.contains("Requires a coastal city") && !h.contains("Requires a landmass"), "{u}: {h}");
        }
    }

    /// The terrain ban of a ship ends at its own borders, a land unit's does not (F1716).
    #[test]
    fn a_ships_terrain_ban_is_outside_its_borders() {
        has(&help("UNIT_WORKBOAT"), &["[ICON_BULLET]Cannot Enter Ocean outside your borders"]);
        let drown = help("UNIT_DROWN");
        assert!(drown.contains("Cannot Enter Ocean") && !drown.contains("outside your borders"), "{drown}");
    }

    /// A free pick is promised only where it can open a career slot: not to a unit upgraded from
    /// level 4 or 6 (the audit's F1453).
    #[test]
    fn a_free_pick_is_promised_only_where_it_opens_a_slot() {
        let d = ffh_data::global();
        for u in d.units.keys() {
            let opens = d.units[u].free_promotion_pick > 0 && d.units[u].min_level < 3;
            assert_eq!(effects(d, u).contains("Unit starts with +1 free promotion(s)"), opens, "{}", d.units[u].base.type_);
        }
        for u in ["UNIT_MAGE", "UNIT_ILLUSIONIST", "UNIT_ARCHMAGE", "UNIT_HIGH_PRIEST_OF_LEAVES"] {
            assert!(!help(u).contains("free promotion(s)"), "{}", help(u));
        }
    }

    /// There is no espionage, so no unit offers to investigate a city (the Shadow and Loki did).
    #[test]
    fn no_unit_says_it_investigates_cities() {
        let d = ffh_data::global();
        for u in d.units.keys() {
            assert!(!effects(d, u).to_lowercase().contains("investigate"), "{}", d.units[u].base.type_);
        }
    }

    #[test]
    fn every_unit_has_its_line_and_no_unfilled_placeholder() {
        let d = ffh_data::global();
        for u in d.units.keys() {
            let h = effects(d, u);
            let name = crate::names::name(d, u);
            assert!(h.contains("[ICON_MOVES]"), "{name}: {h}");
            let b = h.as_bytes();
            assert!(!b.windows(3).any(|w| w[0] == b'%' && matches!(w[1], b's' | b'd' | b'D' | b'F') && w[2].is_ascii_digit()), "{name}: {h}");
            assert!(!h.contains("TXT_KEY_") && !h.contains("[NUM"), "{name}: {h}");
            assert!(!h.contains("[NEWLINE][NEWLINE]") && !h.ends_with(NEWLINE), "{name}: {h}");
            // Links and colours are closed.
            assert_eq!(h.matches("[LINK=").count(), h.matches("[\\LINK]").count(), "{name}: {h}");
            assert_eq!(h.matches("[COLOR_").count() - h.matches("[COLOR_REVERT]").count(), h.matches("[COLOR_REVERT]").count(), "{name}: {h}");
        }
    }

    /// A line the card leaves out of its sections: those it shows by its structure (the strength
    /// and moves line (the first), the stat sheet, the row patterns, "Starts with", the ability
    /// lines and "Upgrades To"), and a land type's (`sheet`) immunity to first strikes, which does
    /// nothing in a land battle.
    fn structural(d: &GameData, first: bool, sheet: bool, l: &str) -> bool {
        let immune = txt(d, "TXT_KEY_UNIT_IMMUNE_FIRST_STRIKES", &[]);
        if sheet && l == immune.strip_prefix("[ICON_BULLET]").unwrap_or(&immune) {
            return true;
        }
        let ability = txt(d, "TXT_KEY_UNIT_SPELL_ABILITY", &[Arg::S("\u{1}")]);
        let (pre, post) = ability.split_once('\u{1}').unwrap();
        let pre = pre.strip_prefix("[ICON_BULLET]").unwrap_or(pre);
        let starts = txt(d, "TXT_KEY_UNIT_STARTS_WITH", &[]);
        let starts = starts.strip_prefix("[ICON_BULLET]").unwrap_or(&starts).to_string();
        first
            || l.starts_with("In battle: HP ")
            || l.starts_with("In battle: heals ")
            || ["front", "middle", "rear"].iter().any(|r| l.starts_with(&format!("In battle, {r} row: ")))
            || l.starts_with(&starts)
            || (l.starts_with(pre) && l.ends_with(post))
            || l.starts_with(&format!("{}: ", txt(d, "TXT_KEY_PEDIA_UPGRADES_TO", &[])))
    }

    /// Every line of `effects` is in exactly one place: one section of the card, or left out as a
    /// line the card shows by its structure (and only those are left out); the sections' lines are
    /// `effects`' in order, then the battle section's engagement notes.
    #[test]
    fn every_line_lands_in_one_section() {
        let d = ffh_data::global();
        for u in d.units.keys() {
            let name = &d.units[u].base.type_;
            let b = build(d, u);
            let all: Vec<String> = effects(d, u).split(NEWLINE).filter_map(card_line).collect();
            let got = lines(&b);
            assert_eq!(got.iter().map(|(_, l)| l.clone()).collect::<Vec<_>>(), all, "{name}");
            for (k, (sec, l)) in got.iter().enumerate() {
                assert_eq!(sec.is_none(), structural(d, k == 0, d.units[u].stats.is_some(), l), "{name}: {sec:?} {l}");
            }
            let c = card(d, u);
            let mut expect: Vec<(Section, Vec<String>)> = Vec::new();
            for s in Section::ALL {
                let mut ls: Vec<String> = got.iter().filter(|(x, _)| *x == Some(s)).map(|(_, l)| card_form(&b, s, l.clone())).collect();
                if s == Section::Battle {
                    if let Some(n) = super::super::engagement_notes(d, "UnitType", u.idx()) {
                        ls.extend(n.split(NEWLINE).skip(1).filter_map(card_line).filter(|l| l.starts_with("Blitz")));
                    }
                }
                if !ls.is_empty() {
                    expect.push((s, ls));
                }
            }
            assert_eq!(c.sections, expect, "{name}");
            for (s, ls) in &c.sections {
                assert!(ls.iter().all(|l| !l.starts_with("[ICON_BULLET]") && !l.trim().is_empty()), "{name}: {ls:?}");
                assert!(ls.iter().all(|l| !l.starts_with("In battle") && !l.contains(" units units") && !l.contains("Units units")), "{name}: {s:?} {ls:?}");
            }
        }
    }

    fn section_of<'a>(c: &'a Card, s: Section) -> &'a [String] {
        c.sections.iter().find(|(x, _)| *x == s).map_or(&[], |(_, l)| l.as_slice())
    }

    #[test]
    fn armageddon_units_show_conditional_abilities_on_the_live_battle_card() {
        let d = ffh_data::global();
        for (unit, condition) in [
            ("UNIT_SOLAR_PRIEST", "Sunburst replaces Flare"),
            ("UNIT_BLACK_WIDOW", "poison attack"),
            ("UNIT_FUSILIER", "same lane"),
            ("UNIT_CINDER_ANGEL", "+15 Magic Defense"),
            ("UNIT_ASHEN_SERAPH", "Cannons"),
        ] {
            let c = card(d, d.t(unit));
            assert!(section_of(&c, Section::Battle).iter().any(|l| l.contains(condition)), "{unit} {:?}", c.sections);
        }
    }

    #[test]
    fn sections_spot_checks() {
        let d = ffh_data::global();
        let axe = card(d, d.t::<UnitType>("UNIT_AXEMAN"));
        assert!(section_of(&axe, Section::Requires).iter().any(|l| l.contains("Requires Bronze Working")), "{:?}", axe.sections);
        assert!(section_of(&axe, Section::Bonuses).iter().any(|l| l == "+10% City Attack"), "{:?}", axe.sections);
        assert!(axe.sections.iter().all(|(_, ls)| ls.iter().all(|l| !l.starts_with("In battle: HP"))));
        let donal = card(d, d.t::<UnitType>("UNIT_DONAL"));
        assert!(section_of(&donal, Section::Availability).iter().any(|l| l.starts_with("World Unit (")), "{:?}", donal.sections);
        assert!(section_of(&donal, Section::Availability).iter().any(|l| l.contains("Unique Unit for")), "{:?}", donal.sections);
        assert!(donal.abilities.contains(&d.t::<SpellType>("SPELL_HOPE")), "{:?}", donal.abilities);
        let warrior = card(d, d.t::<UnitType>("UNIT_WARRIOR"));
        assert!(warrior.upgrades_to.contains(&d.t::<UnitType>("UNIT_AXEMAN")), "{:?}", warrior.upgrades_to);
        assert_eq!(warrior.sections.first().map(|(s, _)| *s), Some(Section::Bonuses), "{:?}", warrior.sections);
        // The battle section without "In battle: "; the builds by their short names.
        let catapult = card(d, d.t::<UnitType>("UNIT_CATAPULT"));
        assert!(section_of(&catapult, Section::Battle).iter().any(|l| l == "+100% damage to large units"), "{:?}", catapult.sections);
        assert!(!section_of(&catapult, Section::Battle).iter().any(|l| l.contains("Collateral damage splashes")), "{:?}", catapult.sections);
        // No unit builds a mana node: a caster has no builds line.
        let mage = card(d, d.t::<UnitType>("UNIT_MAGE"));
        assert!(!mage.sections.iter().any(|(_, ls)| ls.iter().any(|l| l.starts_with("Can build"))), "{:?}", mage.sections);
        let boat = card(d, d.t::<UnitType>("UNIT_WORKBOAT"));
        let builds: Vec<&String> = boat.sections.iter().flat_map(|(_, ls)| ls.iter()).filter(|l| l.starts_with("Can build: ")).collect();
        assert!(builds.len() == 1 && builds[0].contains("Fishing Boats") && builds[0].contains("Whaling Boats") && !builds[0].contains("Build "), "{:?}", boat.sections);
        // Each ability once, though a spell may be listed both by unit and by class.
        for u in d.units.keys() {
            let a = card(d, u).abilities;
            let mut seen = a.clone();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), a.len(), "{}", d.units[u].base.type_);
        }
    }

    #[test]
    #[ignore]
    fn print_sections() {
        let d = ffh_data::global();
        for n in ["UNIT_WARRIOR", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_DONAL", "UNIT_MAGE", "UNIT_CATAPULT", "UNIT_GALLEY", "UNIT_PROPHET", "UNIT_SETTLER", "UNIT_ARCHMAGE", "UNIT_PRIEST_OF_LEAVES", "UNIT_BERSERKER"] {
            let c = card(d, d.t::<UnitType>(n));
            println!("== {n} abilities {:?} upgrades {:?}", c.abilities, c.upgrades_to);
            for (s, ls) in c.sections {
                println!("  [{}]", s.title());
                for l in ls {
                    println!("    {l}");
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn dump_all_effects() {
        let d = ffh_data::global();
        let mut out = String::new();
        for u in d.units.keys() {
            out.push_str(&format!("== {}\n{}\n", d.units[u].base.type_, effects(d, u)));
        }
        std::fs::write(std::env::var("FFH_DUMP").unwrap(), out).unwrap();
    }

    #[test]
    #[ignore]
    fn print_samples() {
        for u in ["UNIT_WARRIOR", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_SLAVE", "UNIT_WORKER", "UNIT_MUD_GOLEM", "UNIT_WORKBOAT", "UNIT_SCOUT", "UNIT_PROPHET", "UNIT_DONAL", "UNIT_GALLEY", "UNIT_ADEPT", "UNIT_ARCANE_BARGE", "UNIT_PRIEST_OF_LEAVES", "UNIT_ARCHMAGE", "UNIT_ANGEL", "EQUIPMENT_ATHAME", "UNIT_ACHERON"] {
            println!("== {u}\n{}\n", help(u).replace("[NEWLINE]", "\n"));
        }
    }
}
