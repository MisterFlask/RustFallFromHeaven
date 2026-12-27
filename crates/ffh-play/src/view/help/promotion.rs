//! What a promotion does: C++ `CvGameTextMgr::parsePromotionHelp` (its `pcNewline`, each line's
//! start, is the help's line break here, as in the pedia), then what it takes to choose it on a
//! level-up, which FFH2's help leaves to the pedia's buttons (Python
//! `CvPediaPromotion.placePrereqs` and `placeUnitGroups`; the rules: C++
//! `CvUnit::canAcquirePromotion`).

use ffh_data::*;

use super::{finish, pattern_mark, req, txt, Arg, NEWLINE};
use crate::names::{self, and_list, display, or_list};

/// One line of the help: C++ `szBuffer.append(pcNewline); szBuffer.append(gDLL->getText(..))`.
fn line(b: &mut String, d: &GameData, key: &str, args: &[Arg]) {
    b.push_str(NEWLINE);
    b.push_str(&txt(d, key, args));
}

/// A stat's name in the help (docs/UNIT_STATS.md).
pub fn stat_name(s: StatType) -> &'static str {
    match s {
        StatType::Hp => "HP",
        StatType::Attack => "Attack",
        StatType::Defense => "Defense",
        StatType::Magic => "Magic",
        StatType::MagicDefense => "Magic defense",
        StatType::Accuracy => "Accuracy",
        StatType::Evasion => "Evasion",
        StatType::Crit => "Crit",
        StatType::Speed => "Speed",
    }
}

/// The battle magic of a unit type or promotion (docs/CARDS.md, "New data keys"), a line each:
/// what its spells, presence and hits do in a formation battle. Bare rules text.
pub(super) fn magic_lines(b: &mut String, d: &GameData, m: &BattleMagic) {
    let BattleMagic {
        spell_power,
        damage_only,
        spell_pattern,
        front_caster,
        hex_ward,
        end_charms,
        presence,
        revive,
        dispel,
        damage_vs_summons,
        spell,
        strike_spell,
        opening_cast,
        death_recall,
        familiar,
    } = m;
    let mut say = |text: String| {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]In battle: ");
        b.push_str(&text);
    };
    if *spell_power != 0 {
        say(format!("{spell_power:+}% damage of its damage spells, the magic bolt included"));
    }
    if *damage_only {
        say("it casts no charms, hexes or heals".to_string());
    }
    if let Some(p) = spell_pattern {
        say(format!("its damage spells, the magic bolt included, hit with the {} pattern", pattern_mark(*p)));
    }
    if *front_caster {
        say("from the front row it casts as many spells as from its best row".to_string());
    }
    if *hex_ward {
        say("while it is on the field, enemy hexes have no effect on its side".to_string());
    }
    if *end_charms {
        say("while it is on the field, the enemy side's charms end as the second pass starts".to_string());
    }
    match presence {
        Some(Presence::Grounding) => say("as a pre-battle hex, while it is in the line at the start, enemy charges are strikes for the battle (front of a lane, no charge bonus)".to_string()),
        Some(Presence::Madness) => say("as a pre-battle hex, while it is in the line at the start, the enemy unit with the highest attack hits its own side in the first pass".to_string()),
        None => {}
    }
    if *revive > 0 {
        say(format!("once per battle, its heal also brings back the first unit of its side that fell, at {revive}% HP, in its cell if free, else the rear cell of its lane"));
    }
    if *dispel {
        say("each hit it lands ends the target's charms and the attack, defense, magic defense, and first strikes from its dispellable promotions for the rest of the battle; damage resistances stay".to_string());
    }
    if *damage_vs_summons != 0 {
        say(format!("{damage_vs_summons:+}% damage to temporary summoned units (bound summons included) and illusions"));
    }
    if let Some(s) = spell {
        say(format!("knows the battle spell {}", display(d, *s)));
    }
    if let Some(s) = strike_spell {
        say(format!("casts {} in place of its first strike, with half its attack as its magic", display(d, *s)));
    }
    if *opening_cast {
        say("when its tile is attacked, it casts its damage spell (else the magic bolt) before the first pass; the promotion is then lost".to_string());
    }
    if *death_recall {
        say("when a hit would kill it, it leaves the battle and returns to the capital with 1 HP; the promotion is then lost".to_string());
    }
    if *familiar {
        say("bound to a caster in its squad, it takes the first spell or shot aimed at that caster; the caster gains 1 XP a turn while they share a plot".to_string());
    }
}

/// The battle kit of a unit type or promotion (docs/CARDS.md, "New data keys"; the batch "battle
/// more"), a line each: its shield, drums, charge, immunities and the defence it gives its plot's
/// defenders. Bare rules text.
pub(super) fn kit_lines(b: &mut String, k: &BattleKit) {
    let BattleKit { shield, drums, charge_anywhere, immune_spells, immune_charms, immune_hexes, defender_defense, wild } = k;
    let mut say = |text: String| {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]In battle: ");
        b.push_str(&text);
    };
    if *shield > 0 {
        say(format!("in the front row, it takes the shots, stones and damage spells aimed at the units in its lane; {shield}% less damage from shots, stones and spells"));
    }
    if *drums > 0 {
        say(format!("while it fights, its side is immune to fear and has +{drums} speed in the first pass"));
    }
    if *wild != 0 {
        say(format!("each of its attacks has a {wild}% chance to hit the nearest unit of its own squad instead of an enemy"));
    }
    if *charge_anywhere {
        say("its Charge works on any ground as it does on open ground: it reaches any enemy".to_string());
    }
    let immune: Vec<&str> = [(*immune_spells, "spell damage"), (*immune_charms, "charms"), (*immune_hexes, "hexes")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
    if !immune.is_empty() {
        say(format!("immune to {}", and_list(&immune)));
    }
    if *defender_defense != 0 {
        say(format!("when its plot is attacked, the defender's units have {defender_defense:+}% defence"));
    }
}

/// The battle levers of a unit type or promotion (docs/UNIT_ROLES.md): damage against and
/// resistance to unit combats, armor, armor piercing, pursuit; one line each.
/// The unit combats of `per` with a value other than 0, grouped by value: each value with the names
/// of its unit combats in the data's order, the groups in the order of their first unit combat.
pub(super) fn by_percent(d: &GameData, per: &IdxVec<UnitCombatType, i32>) -> Vec<(i32, Vec<String>)> {
    let mut out: Vec<(i32, Vec<String>)> = Vec::new();
    for (c, &v) in per.iter_enumerated() {
        if v == 0 {
            continue;
        }
        let name = display(d, c).into_owned();
        match out.iter_mut().find(|(x, _)| *x == v) {
            Some((_, names)) => names.push(name),
            None => out.push((v, vec![name])),
        }
    }
    out
}

pub(super) fn lever_lines(
    b: &mut String,
    d: &GameData,
    damage_vs: &IdxVec<UnitCombatType, i32>,
    resist_vs: &IdxVec<UnitCombatType, i32>,
    armor: i32,
    piercing: bool,
    pursuit: bool,
) {
    // One line per percentage, naming its unit combats (their names say "Units" themselves).
    for (v, names) in by_percent(d, damage_vs) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: {v:+}% damage to {}", and_list(&names)));
    }
    for (v, names) in by_percent(d, resist_vs) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: {:+}% damage from {}", -v, and_list(&names)));
    }
    if armor != 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: armor {armor} (HP off each physical hit taken)"));
    }
    if piercing {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]In battle: its hits ignore armor");
    }
    if pursuit {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]In battle: its hits cannot be withdrawn from");
    }
}

/// Points of attack and defense as a ship's strength, ten points to one: "+1", "-0.5". Ships show
/// strength, not the ratings (docs/UNIT_STATS.md, section 10).
pub(super) fn ship_strength(points: i32) -> String {
    let sign = if points < 0 { '-' } else { '+' };
    let n = points.abs();
    match n % 10 {
        0 => format!("{sign}{}", n / 10),
        tenths => format!("{sign}{}.{tenths}", n / 10),
    }
}

/// The battle stats a promotion changes, a line each: "+20% Attack", "+10 Defense", "-1 Speed". The
/// duel of ships reads attack and defense only (docs/NAVAL.md): the other lines of a promotion ships
/// may have (`naval`) say so, and one only the naval unit combat may have (`ships_only`) gives its
/// points in strength, with the ratings of the naval types that have a stat sheet and no strength
/// (the Airship).
fn stat_lines(b: &mut String, d: &GameData, changes: &[StatChange; StatType::NUM], naval: bool, ships_only: bool) {
    let (attack, defense) = (changes[StatType::Attack.idx()].flat, changes[StatType::Defense.idx()].flat);
    if ships_only && attack == defense && attack != 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]{} Strength", ship_strength(attack)));
        let combat = Some(d.t::<UnitCombatType>("UNITCOMBAT_NAVAL"));
        let rated: Vec<String> =
            d.units.keys().filter(|&u| d.units[u].unit_combat_type == combat && d.units[u].stats.is_some()).map(|u| display(d, u).into_owned()).collect();
        if !rated.is_empty() {
            b.push_str(&format!(" ({}: {attack:+} Attack and Defense)", and_list(&rated)));
        }
    }
    for s in StatType::ALL {
        if ships_only && matches!(s, StatType::Attack | StatType::Defense) {
            let c = changes[s.idx()];
            if c.flat != 0 && attack != defense {
                b.push_str(NEWLINE);
                b.push_str(&format!("[ICON_BULLET]{} Strength ({})", ship_strength(c.flat), stat_name(s).to_lowercase()));
            }
            if c.percent != 0 {
                b.push_str(NEWLINE);
                b.push_str(&format!("[ICON_BULLET]{:+}% {}", c.percent, stat_name(s)));
            }
            continue;
        }
        let where_ = if naval && !matches!(s, StatType::Attack | StatType::Defense) { " (land battles only)" } else { "" };
        let c = changes[s.idx()];
        if c.flat != 0 {
            b.push_str(NEWLINE);
            b.push_str(&format!("[ICON_BULLET]{:+} {}{where_}", c.flat, stat_name(s)));
        }
        if c.percent != 0 {
            b.push_str(NEWLINE);
            b.push_str(&format!("[ICON_BULLET]{:+}% {}{where_}", c.percent, stat_name(s)));
        }
    }
}

/// The stats `changes` changes, by their short names: "+5% MAG", "+1 EVA".
fn short_changes(changes: &[StatChange; StatType::NUM]) -> Vec<String> {
    StatType::ALL
        .into_iter()
        .filter_map(|s| {
            let c = changes[s.idx()];
            if c.percent != 0 {
                Some(format!("{:+}% {}", c.percent, s.abbr()))
            } else if c.flat != 0 {
                Some(format!("{:+} {}", c.flat, s.abbr()))
            } else {
                None
            }
        })
        .collect()
}

/// The sphere whose rank II or III promotion `p` is, and the Channeling rank it comes with: no unit
/// chooses it, a caster of the sphere learns it (`Game::learn_sphere`). `None` for any other
/// promotion, rank I included (the Spire of the Archmagi lets a new caster choose one).
fn sphere_rank(d: &GameData, p: PromotionType) -> Option<(String, PromotionType)> {
    let info = &d.promotions[p];
    let channeling = [info.prereq_promotion, info.promotion_prereq_and]
        .into_iter()
        .flatten()
        .find(|&q| d.promotions[q].base.type_.starts_with("PROMOTION_CHANNELING"))?;
    for &t in &d.training_promotions {
        let Some(first) = d.promotions[t].training.and_then(|x| x.sphere()) else { continue };
        let second = d.promotions[first].promotion_next_level;
        let third = second.and_then(|r| d.promotions[r].promotion_next_level);
        if second == Some(p) || third == Some(p) {
            // The choice's name is "Mind \u{b7} Mirror Image".
            let name = display(d, t);
            let sphere = name.split(" \u{b7} ").next().unwrap_or(&name).to_owned();
            return Some((sphere, channeling));
        }
    }
    None
}

/// A requirement line: `line` without the warning colour (`super::unwarned`).
fn line_req(b: &mut String, d: &GameData, key: &str, args: &[Arg]) {
    b.push_str(NEWLINE);
    b.push_str(&req(d, key, args));
}

/// The line of an aura spell (never cast): "Aura: Haste (gives Hasted)".
pub(super) fn aura_line(d: &GameData, a: SpellType) -> String {
    let spell = &d.spells[a];
    let gives: Vec<String> = [spell.add_promotion_type1, spell.add_promotion_type2, spell.add_promotion_type3].into_iter().flatten().map(|q| display(d, q).into_owned()).collect();
    format!("[ICON_BULLET][KW=KEYWORD_AURA]Aura[\\KW]: {} (gives {})", display(d, a), gives.join(", "))
}

/// What promotion `p` does (Civ4 markup, lines joined by `[NEWLINE]`; empty when there is nothing to
/// say). Every field of the promotion is either described here or named as not shown, so that a
/// new field cannot go unnoticed (the build fails until it is listed).
pub fn effects(d: &GameData, p: PromotionType) -> String {
    let PromotionInfo {
        base,
        prereq_promotion,
        prereq_or_promotion1,
        prereq_or_promotion2,
        tech_prereq,
        state_religion_prereq,
        visibility_change,
        moves_change,
        move_discount_change,
        air_range_change,
        intercept_change,
        evasion_change,
        withdrawal_change,
        cargo_change,
        collateral_damage_change,
        bombard_rate_change,
        first_strikes_change,
        chance_first_strikes_change,
        enemy_heal_change,
        neutral_heal_change,
        friendly_heal_change,
        same_tile_heal_change,
        adjacent_tile_heal_change,
        stat_changes,
        training,
        growth,
        anti_flank,
        damage_vs,
        resist_vs,
        armor,
        armor_piercing,
        pursuit,
        magic,
        kit,
        damage_vs_guards,
        naval_damage_vs,
        spell_damage_modify,
        city_attack_percent,
        city_defense_percent,
        hills_attack_percent,
        hills_defense_percent,
        revolt_protection,
        collateral_damage_protection,
        pillage_change,
        upgrade_discount,
        experience_percent,
        kamikaze_percent,
        // The Warlords Great General's promotion (it also hides the promotion from the pedia);
        // FfH2 has none.
        leader: _,
        blitz,
        amphib,
        river,
        enemy_route,
        always_heal,
        hills_double_move,
        immune_to_first_strikes,
        terrain_attack_percent,
        terrain_defense_percent,
        feature_attack_percent,
        feature_defense_percent,
        unit_combat_modifier_percent,
        domain_modifier_percent,
        terrain_double_move,
        feature_double_move,
        unit_combat,
        // ---- FfH ----
        // Read by the rules only, never described by FFH2: the unit is played by the AI
        // (Enraged: its XML help says so), cannot attack (Charmed: likewise), Dispel Magic
        // removes it, a mutation may grant it, an upgrade to a unit combat it is not for drops
        // it, the strength the Armageddon Counter gives (Stigmata: its XML help says so).
        ai_control: _,
        only_defensive: _,
        dispellable: _,
        mutation: _,
        validate: _,
        combat_percent_global_counter: _,
        // Never applied by the rules (C++ reads it, no unit uses it; the AI weighs it).
        // Equipment and races: no unit chooses them (no requirements below).
        equipment,
        race,
        // Only a living unit may have it (a requirement below).
        prereq_alive,
        boarding,
        double_fortify_bonus,
        fear,
        flying,
        held,
        ignore_building_defense,
        immortal,
        immune_to_capture,
        immune_to_defensive_strike,
        immune_to_fear,
        immune_to_magic,
        invisible,
        not_alive,
        removed_by_casting,
        removed_by_combat,
        removed_when_healed,
        see_invisible,
        // Only a duel on water reads them: no formation battle does (docs/COMBAT_INVENTORY.md).
        target_weakest_unit: _,
        target_weakest_unit_counter: _,
        twincast,
        water_walking,
        false_colours,
        ambush,
        // AI weight.
        ai_weight: _,
        betrayal_chance,
        better_defender_than_percent,
        caster_resist_modify,
        combat_capture_percent,
        combat_heal_percent,
        combat_limit,
        combat_percent_in_borders,
        defensive_strike_chance,
        defensive_strike_damage,
        expire_chance,
        free_xp_per_turn,
        free_xp_from_combat,
        gold_from_combat,
        min_level,
        modify_global_counter,
        modify_global_counter_on_combat,
        resist_magic,
        spell_caster_xp,
        work_rate_modify,
        soldier_percent,
        capture_unit_combat,
        promotion_combat_apply,
        promotion_immune1,
        promotion_immune2,
        promotion_immune3,
        promotion_summon_perk,
        bonus_prereq,
        promotion_prereq_or3,
        promotion_prereq_or4,
        promotion_prereq_and,
        // UI: the unit panel shows only the highest of a line of promotions (Python
        // `CvMainInterface`).
        promotion_next_level: _,
        // A callback each turn (a familiar): its help says what it does.
        py_per_turn: _,
        promotion_combat_type,
        promotion_combat_mod,
        bonus_affinity,
        damage_type_attack,
        damage_type_resist,
        first_melee_pattern,
        heal_behind,
        unit_classes,
        attack_damage_type,
    } = &d.promotions[p];
    let b = &mut String::new();
    if let Some(choice) = training {
        let label = match choice {
            Training::Primary(_) => "Primary archetype",
            Training::Role(_) => "Role",
            Training::Sphere(..) => "Primary sphere",
            Training::SecondSphere(..) => "Secondary sphere",
            Training::Specialty(_) => "Secondary specialty",
            Training::Mutation(_) => "Chaos II mutation",
        };
        let mut lines = vec![label.to_owned(), names::text(d, &base.help).to_string()];
        let per_level = short_changes(growth);
        if !per_level.is_empty() {
            lines.push(format!("Each level after 1  ·  {}", per_level.join(", ")));
        }
        if let Some(mut rank) = choice.sphere() {
            for tier in ["I", "II", "III"] {
                let mut spells: Vec<_> = d.spells.keys().filter(|&s| {
                    let spell = &d.spells[s];
                    spell.promotion_prereq1 == Some(rank) && !spell.wonder_outcome
                }).map(|s| {
                    // Channeling comes with the sphere's rank; any other second promotion is a
                    // condition of its own (Repair: Dwarven).
                    match d.spells[s].promotion_prereq2.filter(|&q| !d.promotions[q].base.type_.starts_with("PROMOTION_CHANNELING")) {
                        Some(q) => format!("{} ({} only)", display(d, s), display(d, q)),
                        None => display(d, s).into_owned(),
                    }
                }).collect();
                if d.promotions[rank].base.type_ == "PROMOTION_CHAOS2" {
                    spells.push("Mutation (one permanent random attack)".into());
                }
                spells.dedup();
                // What the rank itself gives, from either slot (Metamagic's ranks alone).
                let own = &d.promotions[rank];
                spells.extend(short_changes(&own.stat_changes));
                if own.spell_damage_modify != 0 {
                    spells.push(format!("{:+} spell damage outside battles", own.spell_damage_modify));
                }
                if own.caster_resist_modify != 0 {
                    spells.push(format!("{:+}% target magic resistance outside battles", own.caster_resist_modify));
                }
                if !spells.is_empty() { lines.push(format!("{tier}  ·  {}", spells.join(", "))); }
                let Some(next) = d.promotions[rank].promotion_next_level else { break };
                rank = next;
            }
        }
        return lines.join(NEWLINE);
    }

    for (has, key) in [
        (*blitz, "TXT_KEY_PROMOTION_BLITZ_TEXT"),
        (*amphib, "TXT_KEY_PROMOTION_AMPHIB_TEXT"),
        (*river, "TXT_KEY_PROMOTION_RIVER_ATTACK_TEXT"),
        (*enemy_route, "TXT_KEY_PROMOTION_ENEMY_ROADS_TEXT"),
        (*always_heal, "TXT_KEY_PROMOTION_ALWAYS_HEAL_TEXT"),
        (*hills_double_move, "TXT_KEY_PROMOTION_HILLS_MOVE_TEXT"),
    ] {
        if has {
            line(b, d, key, &[]);
        }
    }
    // Ships fight a duel, land units a formation battle (docs/NAVAL.md), and each reads its own
    // stats. In a land battle a first strike is speed, and immunity to them does nothing.
    let for_ships = unit_combat[d.t::<UnitCombatType>("UNITCOMBAT_NAVAL")];
    let ships_only = for_ships && unit_combat.iter().filter(|&&c| c).count() == 1;
    if *immune_to_first_strikes && for_ships {
        line(b, d, "TXT_KEY_PROMOTION_IMMUNE_FIRST_STRIKES_TEXT", &[]);
    }
    for t in d.terrains.keys().filter(|&t| terrain_double_move[t]) {
        line(b, d, "TXT_KEY_PROMOTION_DOUBLE_MOVE_TEXT", &[Arg::S(&display(d, t))]);
    }
    for f in d.features.keys().filter(|&f| feature_double_move[f]) {
        line(b, d, "TXT_KEY_PROMOTION_DOUBLE_MOVE_TEXT", &[Arg::S(&display(d, f))]);
    }
    for (n, key) in [
        (*visibility_change, "TXT_KEY_PROMOTION_VISIBILITY_TEXT"),
        (*moves_change, "TXT_KEY_PROMOTION_MOVE_TEXT"),
        // C++ passes the discount negated: a change of the cost.
        (-move_discount_change, "TXT_KEY_PROMOTION_MOVE_DISCOUNT_TEXT"),
        (*air_range_change, "TXT_KEY_PROMOTION_AIR_RANGE_TEXT"),
        (*intercept_change, "TXT_KEY_PROMOTION_INTERCEPT_TEXT"),
        (*evasion_change, "TXT_KEY_PROMOTION_EVASION_TEXT"),
        (*withdrawal_change, "TXT_KEY_PROMOTION_WITHDRAWAL_TEXT"),
        (*cargo_change, "TXT_KEY_PROMOTION_CARGO_TEXT"),
        (*collateral_damage_change, "TXT_KEY_PROMOTION_COLLATERAL_DAMAGE_TEXT"),
        (*bombard_rate_change, "TXT_KEY_PROMOTION_BOMBARD_TEXT"),
    ] {
        if n != 0 {
            line(b, d, key, &[Arg::N(n)]);
        }
    }
    if *first_strikes_change == 1 {
        line(b, d, "TXT_KEY_PROMOTION_FIRST_STRIKE_TEXT", &[Arg::N(*first_strikes_change)]);
    } else if *first_strikes_change != 0 {
        line(b, d, "TXT_KEY_PROMOTION_FIRST_STRIKES_TEXT", &[Arg::N(*first_strikes_change)]);
    }
    if *chance_first_strikes_change == 1 {
        line(b, d, "TXT_KEY_PROMOTION_FIRST_STRIKE_CHANCE_TEXT", &[Arg::N(*chance_first_strikes_change)]);
    } else if *chance_first_strikes_change != 0 {
        line(b, d, "TXT_KEY_PROMOTION_FIRST_STRIKES_CHANCE_TEXT", &[Arg::N(*chance_first_strikes_change)]);
    }
    // Healing: one line when it is the same everywhere (FfH BUG addon, Denev), else one per kind of
    // land.
    let heals = |b: &mut String, n: i32, where_key: &str| {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_PROMOTION_HEALS_EXTRA_TEXT", &[Arg::N(n)]));
        b.push_str(&txt(d, where_key, &[]));
    };
    if enemy_heal_change == neutral_heal_change && enemy_heal_change == friendly_heal_change {
        if *enemy_heal_change != 0 {
            heals(b, *enemy_heal_change, "TXT_KEY_PROMOTION_DAMAGE_TURN_TEXT");
        }
    } else {
        if *enemy_heal_change != 0 {
            heals(b, *enemy_heal_change, "TXT_KEY_PROMOTION_ENEMY_LANDS_TEXT");
        }
        if *neutral_heal_change != 0 {
            heals(b, *neutral_heal_change, "TXT_KEY_PROMOTION_NEUTRAL_LANDS_TEXT");
        }
        if *friendly_heal_change != 0 {
            heals(b, *friendly_heal_change, "TXT_KEY_PROMOTION_FRIENDLY_LANDS_TEXT");
        }
    }
    if *same_tile_heal_change != 0 {
        line(b, d, "TXT_KEY_PROMOTION_HEALS_SAME_TEXT", &[Arg::N(*same_tile_heal_change)]);
    }
    if *adjacent_tile_heal_change != 0 {
        line(b, d, "TXT_KEY_PROMOTION_HEALS_ADJACENT_TEXT", &[Arg::N(*adjacent_tile_heal_change)]);
    }
    // Ships also start with promotions no unit combat may choose (Hero, Undead), and a ship hero that
    // returns is Wounded.
    let ships_have = for_ships
        || base.type_ == "PROMOTION_WOUNDED"
        || d.units.iter().any(|u| u.domain_type == Some(DomainType::DOMAIN_SEA) && u.free_promotions[p]);
    stat_lines(b, d, stat_changes, ships_have, ships_only);
    lever_lines(b, d, damage_vs, resist_vs, *armor, *armor_piercing, *pursuit);
    magic_lines(b, d, magic);
    kit_lines(b, kit);
    if *damage_vs_guards != 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: {damage_vs_guards:+}% damage to city guards"));
    }
    let naval: Vec<String> = naval_damage_vs.iter_enumerated().filter(|x| *x.1 != 0).map(|(c, v)| format!("{v:+}% {}", display(d, c))).collect();
    if !naval.is_empty() {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In naval combat: damage {}", and_list(&naval)));
    }
    if *anti_flank {
        // This game's own (docs/ENGAGEMENTS.md, Q7).
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Anti-flanking in battle (a unit that strikes from the row it prefers): enemy flankers attack it first whenever it is in their reach");
    }
    // The great-person cards' keys (docs/CARDS.md, section 2).
    if let Some(pattern) = first_melee_pattern {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: its Strike or Charge in the first pass has the {} pattern", pattern_mark(*pattern)));
    }
    if *heal_behind > 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: after the first pass it heals the nearest ally behind it in its lane {heal_behind} HP"));
    }
    if let Some(dt) = attack_damage_type {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]In battle: its physical attack deals {} damage (the target's resistance to it cuts the attack)", display(d, *dt).to_lowercase()));
    }
    if !unit_classes.is_empty() {
        let names: Vec<String> = unit_classes.iter().map(|&k| display(d, k).to_string()).collect();
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Only for: {}", names.join(", ")));
    }
    if *spell_damage_modify != 0 {
        line(b, d, "TXT_KEY_PROMOTION_SPELL_DAMAGE_MODIFY", &[Arg::N(*spell_damage_modify)]);
    }
    // Attack and defence: one "strength" line when they are equal (FfH BUG addon, Denev).
    if city_attack_percent == city_defense_percent {
        if *city_attack_percent != 0 {
            line(b, d, "TXT_KEY_UNIT_CITY_STRENGTH_MOD", &[Arg::N(*city_attack_percent)]);
        }
    } else {
        if *city_attack_percent != 0 {
            line(b, d, "TXT_KEY_PROMOTION_CITY_ATTACK_TEXT", &[Arg::N(*city_attack_percent)]);
        }
        if *city_defense_percent != 0 {
            line(b, d, "TXT_KEY_PROMOTION_CITY_DEFENSE_TEXT", &[Arg::N(*city_defense_percent)]);
        }
    }
    if hills_attack_percent == hills_defense_percent {
        if *hills_attack_percent != 0 {
            line(b, d, "TXT_KEY_UNIT_HILLS_STRENGTH", &[Arg::N(*hills_attack_percent)]);
        }
    } else {
        if *hills_attack_percent != 0 {
            line(b, d, "TXT_KEY_UNIT_HILLS_ATTACK", &[Arg::N(*hills_attack_percent)]);
        }
        if *hills_defense_percent != 0 {
            line(b, d, "TXT_KEY_PROMOTION_HILLS_DEFENSE_TEXT", &[Arg::N(*hills_defense_percent)]);
        }
    }
    for (n, key) in [
        (*revolt_protection, "TXT_KEY_PROMOTION_REVOLT_PROTECTION_TEXT"),
        (*collateral_damage_protection, "TXT_KEY_PROMOTION_COLLATERAL_PROTECTION_TEXT"),
        (*pillage_change, "TXT_KEY_PROMOTION_PILLAGE_CHANGE_TEXT"),
    ] {
        if n != 0 {
            line(b, d, key, &[Arg::N(n)]);
        }
    }
    if *upgrade_discount == 100 {
        line(b, d, "TXT_KEY_PROMOTION_UPGRADE_DISCOUNT_FREE_TEXT", &[]);
    } else if *upgrade_discount != 0 {
        line(b, d, "TXT_KEY_PROMOTION_UPGRADE_DISCOUNT_TEXT", &[Arg::N(*upgrade_discount)]);
    }
    if *experience_percent != 0 {
        line(b, d, "TXT_KEY_PROMOTION_FASTER_EXPERIENCE_TEXT", &[Arg::N(*experience_percent)]);
    }
    if *kamikaze_percent != 0 {
        line(b, d, "TXT_KEY_PROMOTION_KAMIKAZE_TEXT", &[Arg::N(*kamikaze_percent)]);
    }
    // Terrain and feature strength: one line when attack and defence are equal (FfH BUG addon).
    let place_strength = |b: &mut String, attack: i32, defense: i32, place: &str| {
        if attack == defense {
            if attack != 0 {
                line(b, d, "TXT_KEY_UNIT_STRENGTH", &[Arg::N(attack), Arg::S(place)]);
            }
        } else {
            if attack != 0 {
                line(b, d, "TXT_KEY_PROMOTION_ATTACK_TEXT", &[Arg::N(attack), Arg::S(place)]);
            }
            if defense != 0 {
                line(b, d, "TXT_KEY_PROMOTION_DEFENSE_TEXT", &[Arg::N(defense), Arg::S(place)]);
            }
        }
    };
    for t in d.terrains.keys() {
        place_strength(b, terrain_attack_percent[t], terrain_defense_percent[t], &display(d, t));
    }
    for f in d.features.keys() {
        place_strength(b, feature_attack_percent[f], feature_defense_percent[f], &display(d, f));
    }
    for uc in d.unit_combats.keys().filter(|&uc| unit_combat_modifier_percent[uc] != 0) {
        line(b, d, "TXT_KEY_PROMOTION_VERSUS_TEXT", &[Arg::N(unit_combat_modifier_percent[uc]), Arg::S(&display(d, uc))]);
    }
    for dom in d.domains.keys().filter(|&dom| domain_modifier_percent[dom] != 0) {
        line(b, d, "TXT_KEY_PROMOTION_VERSUS_TEXT", &[Arg::N(domain_modifier_percent[dom]), Arg::S(&display(d, dom))]);
    }

    // FfH.
    if *race {
        line(b, d, "TXT_KEY_PROMOTION_RACE_PEDIA", &[Arg::S(&display(d, p))]);
    }
    for dt in d.damages.keys() {
        let damage = display(d, dt);
        if damage_type_attack[dt] != 0 {
            line(b, d, "TXT_KEY_DAMAGE_TYPE_COMBAT", &[Arg::N(damage_type_attack[dt]), Arg::S(&damage)]);
        }
        if damage_type_resist[dt] == 100 {
            line(b, d, "TXT_KEY_PROMOTION_DAMAGE_TYPE_IMMUNE", &[Arg::S(&damage)]);
        } else if damage_type_resist[dt] != 0 {
            line(b, d, "TXT_KEY_PROMOTION_DAMAGE_TYPE_RESIST", &[Arg::N(damage_type_resist[dt]), Arg::S(&damage)]);
        }
    }
    for bonus in d.bonuses.keys().filter(|&x| bonus_affinity[x] != 0) {
        line(b, d, "TXT_KEY_BONUS_AFFINITY", &[Arg::N(bonus_affinity[bonus]), Arg::S(&display(d, bonus))]);
    }
    if *defensive_strike_chance == 0 {
        if *defensive_strike_damage > 0 {
            line(b, d, "TXT_KEY_PROMOTION_DEFENSIVE_STRIKE_DAMAGE_PEDIA", &[Arg::N(*defensive_strike_damage)]);
        }
    } else if *defensive_strike_damage > 0 {
        line(
            b,
            d,
            "TXT_KEY_PROMOTION_DEFENSIVE_STRIKE_PEDIA",
            &[Arg::N(*defensive_strike_chance), Arg::N(*defensive_strike_damage)],
        );
    } else {
        line(b, d, "TXT_KEY_PROMOTION_DEFENSIVE_STRIKE_CHANCE_PEDIA", &[Arg::N(*defensive_strike_chance)]);
    }
    if *immune_to_defensive_strike {
        line(b, d, "TXT_KEY_PROMOTION_IMMUNE_TO_DEFENSIVE_STRIKE_PEDIA", &[]);
    }
    if *combat_percent_in_borders != 0 {
        line(b, d, "TXT_KEY_PROMOTION_COMBAT_PERCENT_IN_BORDERS", &[Arg::N(*combat_percent_in_borders)]);
    }
    if *better_defender_than_percent < 0 {
        line(b, d, "TXT_KEY_PROMOTION_BETTER_DEFENDER_THAN_PERCENT_LESS", &[]);
    } else if *better_defender_than_percent > 0 {
        line(b, d, "TXT_KEY_PROMOTION_BETTER_DEFENDER_THAN_PERCENT_MORE", &[]);
    }
    if let Some(q) = promotion_combat_apply {
        // (The rules roll `rand(100) <= chance`: one point more than the define.)
        line(b, d, "TXT_KEY_PROMOTION_COMBAT_APPLY", &[Arg::S(&display(d, *q)), Arg::N(d.defines.combat_apply_chance + 1)]);
    }
    if *boarding {
        line(b, d, "TXT_KEY_PROMOTION_BOARDING_PEDIA", &[]);
    }
    if let Some(uc) = capture_unit_combat {
        line(b, d, "TXT_KEY_PROMOTION_CAPTURE_UNITCOMBAT", &[Arg::S(&display(d, *uc))]);
    }
    if *combat_capture_percent != 0 {
        line(b, d, "TXT_KEY_PROMOTION_COMBAT_CAPTURE_PERCENT", &[Arg::N(*combat_capture_percent)]);
    }
    if *combat_heal_percent != 0 {
        line(b, d, "TXT_KEY_PROMOTION_COMBAT_HEAL_PERCENT", &[Arg::N(*combat_heal_percent)]);
    }
    if *combat_limit != 0 {
        let limit = 100 * combat_limit / d.defines.max_hit_points.max(1);
        line(b, d, "TXT_KEY_UNIT_COMBAT_LIMIT", &[Arg::N(limit)]);
    }
    if *fear {
        line(b, d, "TXT_KEY_PROMOTION_FEAR_PEDIA", &[]);
    }
    if *free_xp_per_turn != 0 {
        line(b, d, "TXT_KEY_PROMOTION_FREE_XP_PER_TURN", &[Arg::N(*free_xp_per_turn), Arg::N(d.defines.free_xp_max)]);
    }
    for (n, key) in [
        (*free_xp_from_combat, "TXT_KEY_PROMOTION_FREE_XP_FROM_COMBAT"),
        (*gold_from_combat, "TXT_KEY_UNIT_GOLD_FROM_COMBAT"),
        (*modify_global_counter, "TXT_KEY_MESSAGE_MODIFY_GLOBAL_COUNTER"),
        (*modify_global_counter_on_combat, "TXT_KEY_MESSAGE_MODIFY_GLOBAL_COUNTER_ON_COMBAT"),
    ] {
        if n != 0 {
            line(b, d, key, &[Arg::N(n)]);
        }
    }
    if *spell_caster_xp != 0 {
        line(b, d, "TXT_KEY_PROMOTION_SPELL_CASTER_XP", &[Arg::N(*spell_caster_xp)]);
    }
    for (has, key) in [
        (*flying, "TXT_KEY_PROMOTION_FLYING_PEDIA"),
        (*held, "TXT_KEY_PROMOTION_HELD_PEDIA"),
        (*ignore_building_defense, "TXT_KEY_PROMOTION_IGNORE_BUILDING_DEFENSE"),
        (*immortal, "TXT_KEY_PROMOTION_IMMORTAL_ONCE"),
        (*immune_to_capture, "TXT_KEY_PROMOTION_IMMUNE_TO_CAPTURE_PEDIA"),
        (*immune_to_magic, "TXT_KEY_PROMOTION_IMMUNE_TO_MAGIC_PEDIA"),
        (*immune_to_fear, "TXT_KEY_PROMOTION_IMMUNE_TO_FEAR_PEDIA"),
    ] {
        if has {
            line(b, d, key, &[]);
        }
    }
    for q in [promotion_immune1, promotion_immune2, promotion_immune3].into_iter().flatten() {
        line(b, d, "TXT_KEY_PROMOTION_IMMUNE", &[Arg::S(&display(d, *q))]);
    }
    for (has, key) in [
        (*invisible, "TXT_KEY_PROMOTION_INVISIBLE_PEDIA"),
        (*see_invisible, "TXT_KEY_PROMOTION_SEE_INVISIBLE_PEDIA"),
        (*double_fortify_bonus, "TXT_KEY_PROMOTION_DOUBLE_FORTIFY_BONUS"),
        (*twincast, "TXT_KEY_PROMOTION_TWINCAST_PEDIA"),
        (*water_walking, "TXT_KEY_PROMOTION_WATER_WALKING_PEDIA"),
        (*not_alive, "TXT_KEY_PROMOTION_NOT_ALIVE"),
    ] {
        if has {
            line(b, d, key, &[]);
        }
    }
    // This game's card (docs/CARDS.md, False Colours).
    if *false_colours {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]May attack units of a civ you are at peace with, without a declaration: war follows at the battle, whose defenders get no defensive strikes and no fortification. Not against a civ you have a peace treaty or truce with, nor its vassals. Ends for the whole stack at that battle, or at the end of the turn");
    }
    if *ambush {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET][KW=KEYWORD_AMBUSH]Ambush[\\KW]");
    }
    // This game's (ffh_core::unit::fallen): a hero returns after it dies; Wounds stack.
    if base.type_ == "PROMOTION_HERO" {
        use ffh_core::unit::fallen::{HERO_RECOVERY_TURNS, HERO_RETURN_DAMAGE};
        // (`GameData::engage_extra_actions`: a tier 4 hero gets them once.)
        let (n, tier) = (d.defines.engagement_extra_actions, d.defines.engagement_extra_action_tier);
        if n > 0 {
            let actions = if n == 1 { "action" } else { "actions" };
            b.push_str(NEWLINE);
            b.push_str(&format!("[ICON_BULLET]In land battles: +{n} {actions} in its best row (units of tier {tier} or above already have it)"));
        }
        b.push_str(NEWLINE);
        b.push_str(&format!(
            "[ICON_BULLET]Killed: returns to its capital after {HERO_RECOVERY_TURNS} turns (normal speed), with its promotions and experience, at {}% health, with one more Wound. A ship returns to a coastal city",
            100 - HERO_RETURN_DAMAGE * 100 / d.defines.max_hit_points.max(1)
        ));
    }
    if base.type_ == "PROMOTION_WOUNDED" {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Counts once for each Wound");
    }
    for (n, key) in [
        (*resist_magic, "TXT_KEY_PROMOTION_RESIST"),
        (*caster_resist_modify, "TXT_KEY_PROMOTION_CASTER_RESIST_MODIFY"),
    ] {
        if n != 0 {
            line(b, d, key, &[Arg::N(n)]);
        }
    }
    if base.type_ == "PROMOTION_CHAOS2" {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Mutation grants one permanent random natural attack. It strikes once per battle.");
    }
    // The spells it allows (those whose first promotion it is; not the pedia's hidden ones, not
    // a Wonder-only spell, which no unit casts, and not an aura: its own line below), each with the
    // civilization or religion its casters must be of.
    for s in d.spells.keys() {
        let spell = &d.spells[s];
        if spell.promotion_prereq1 != Some(p) || spell.base.graphical_only || spell.wonder_outcome || spell.aura {
            continue;
        }
        let mut only: Vec<String> = Vec::new();
        if let Some(c) = spell.civilization_prereq {
            let civ = d.text.name(&d.civilizations[c].adjective_key);
            let arcane = spell.unit_combat_prereq == Some(d.t::<UnitCombatType>("UNITCOMBAT_ADEPT"));
            only.push(if arcane { format!("{civ} arcane units only") } else { format!("{civ} only") });
        }
        if let Some(r) = spell.religion_prereq {
            only.push(format!("{} only", display(d, r)));
        }
        let name = display(d, s);
        match spell.promotion_prereq2 {
            None if only.is_empty() => line(b, d, "TXT_KEY_PROMOTION_ALLOWS_TEXT", &[Arg::S(&name)]),
            None => line(b, d, "TXT_KEY_PROMOTION_ALLOWS_TEXT", &[Arg::S(&format!("{name} ({})", only.join(", ")))]),
            Some(q) => {
                only.insert(0, display(d, q).into_owned());
                line(b, d, "TXT_KEY_PROMOTION_ALLOWS_WITH_TEXT", &[Arg::S(&name), Arg::S(&only.join(", "))]);
            }
        }
    }
    if *expire_chance != 0 {
        line(b, d, "TXT_KEY_PROMOTION_EXPIRE_CHANCE", &[Arg::N(*expire_chance)]);
    }
    for (has, key) in [
        (*removed_by_casting, "TXT_KEY_PROMOTION_REMOVED_BY_CASTING"),
        (*removed_by_combat, "TXT_KEY_PROMOTION_REMOVED_BY_COMBAT"),
        (*removed_when_healed, "TXT_KEY_PROMOTION_REMOVED_WHEN_HEALED"),
    ] {
        if has {
            line(b, d, key, &[]);
        }
    }
    if let Some(q) = promotion_summon_perk {
        line(b, d, "TXT_KEY_PROMOTION_SUMMON_PERK", &[Arg::S(&display(d, *q))]);
    }
    // C++ reads the promotion it fights better against without checking it is set (none is
    // missing in FFH2's data): nothing then.
    if let Some(q) = promotion_combat_type.filter(|_| *promotion_combat_mod != 0) {
        line(b, d, "TXT_KEY_PROMOTION_VERSUS_TEXT", &[Arg::N(*promotion_combat_mod), Arg::S(&display(d, q))]);
    }
    if *betrayal_chance != 0 {
        line(b, d, "TXT_KEY_PROMOTION_BETRAYAL_CHANCE", &[Arg::N(*betrayal_chance)]);
    }
    if *work_rate_modify != 0 {
        line(b, d, "TXT_KEY_PROMOTION_WORK_RATE_MODIFY", &[Arg::N(*work_rate_modify)]);
    }
    if *soldier_percent != 0 {
        line(b, d, "TXT_KEY_PROMOTION_SOLDIER_PERCENT", &[Arg::N(*soldier_percent)]);
    }
    // The XML help.
    let help = names::text(d, &base.help);
    if !base.help.is_empty() && help != base.help && !help.trim().is_empty() {
        b.push_str(NEWLINE);
        b.push_str(help);
    }

    // ffh-play's: what it takes to choose it on a level-up (C++ `CvUnit::canAcquirePromotion` and
    // `isPromotionValid`, as the pedia's "Requires" and "Available To" panels show it), in the
    // words C++ `setUnitHelp` uses for a unit's requirements. Nothing for the promotions no unit
    // can choose: races, equipment, the effects of spells and the like (`iMinLevel` -1), those
    // behind a tech nobody can research (Never) and those for no unit combat (only a unit that
    // starts with one may have it, and it has it then).
    // This game's (docs/PORTING.md, "Spells without micromanagement"): the auras it gives its
    // unit (Body I: Haste), never cast.
    for &a in &d.aura_spells {
        let spell = &d.spells[a];
        if spell.promotion_prereq1 != Some(p) {
            continue;
        }
        b.push_str(NEWLINE);
        b.push_str(&aura_line(d, a));
    }
    // A sphere's ranks II and III come with Channeling.
    if let Some((sphere, channeling)) = sphere_rank(d, p) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Learned with the {sphere} sphere at {}", display(d, channeling)));
        return finish(std::mem::take(b));
    }
    // The careers replaced the old tree on land: its rows are for the ships and the casters that
    // do not channel, if for any unit.
    let pick_combats = ffh_core::unit::training::promotion_pick_combats(d, p);
    let chosen_by_none = *min_level == -1 || *race || *equipment || tech_prereq.is_some_and(|t| d.techs[t].disable && d.techs[t].card.is_none()) || !unit_combat.iter().any(|&c| c)
        || pick_combats.is_empty();
    if chosen_by_none {
        return finish(std::mem::take(b));
    }
    let and_ = txt(d, "TXT_KEY_AND", &[]);
    let named = |ps: &[PromotionType]| ps.iter().map(|&q| display(d, q).into_owned()).collect::<Vec<String>>();
    // Both "and" promotions, and one of the "or" ones (counted only with the first of them, as the
    // rules count them).
    let all: Vec<PromotionType> = [*prereq_promotion, *promotion_prereq_and].into_iter().flatten().collect();
    let any: Vec<PromotionType> = match prereq_or_promotion1 {
        Some(first) => [Some(*first), *prereq_or_promotion2, *promotion_prereq_or3, *promotion_prereq_or4].into_iter().flatten().collect(),
        None => Vec::new(),
    };
    let mut needs = and_list(&named(&all));
    if !any.is_empty() {
        if all.is_empty() {
            needs = or_list(&named(&any));
        } else if any.len() == 1 {
            needs = format!("{needs}{and_}{}", or_list(&named(&any)));
        } else {
            needs = format!("{needs}{and_}({})", or_list(&named(&any)));
        }
    }
    if !needs.is_empty() {
        b.push_str(NEWLINE);
        b.push_str(&req(d, "TXT_KEY_REQUIRES", &[]));
        b.push_str(&needs);
    }
    if let Some(t) = tech_prereq {
        line_req(b, d, "TXT_KEY_UNIT_REQUIRES_STRING", &[Arg::S(&display(d, *t))]);
    }
    if let Some(r) = state_religion_prereq {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_TECH_PREREQ_RELIGION", &[Arg::S(&display(d, *r))]));
    }
    // The player must have the resource (C++ `CvPlayer::hasBonus`).
    if let Some(bonus) = bonus_prereq {
        line_req(b, d, "TXT_KEY_UNIT_REQUIRES_STRING", &[Arg::S(&display(d, *bonus))]);
    }
    if *min_level > 0 {
        line_req(b, d, "TXT_KEY_BUILDING_REQUIRES_UNIT_LEVEL", &[Arg::N(*min_level)]);
    }
    if *prereq_alive {
        b.push_str(NEWLINE);
        b.push_str("Requires a living unit");
    }
    // A card's promotion (`Game::unit_promotion_options`): a career offers it last, and one only.
    // Ships and the Homunculus have no career.
    let homunculus = prereq_promotion.is_some_and(|q| d.promotions[q].base.type_ == "PROMOTION_HOMUNCULUS");
    if d.card_promotions.contains(&p) && !for_ships && !homunculus {
        b.push_str(NEWLINE);
        b.push_str("Requires both training choices");
        b.push_str(NEWLINE);
        b.push_str("A unit can have only one Wonder promotion");
    }
    let combats: Vec<String> = pick_combats.iter().map(|&uc| display(d, uc).into_owned()).collect();
    if !combats.is_empty() {
        b.push_str(NEWLINE);
        b.push_str(&format!("{}: {}", txt(d, "TXT_KEY_PEDIA_PROMOTION_UNITS", &[]), combats.join(", ")));
    }
    finish(std::mem::take(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str) -> String {
        let d = ffh_data::global();
        effects(d, d.t::<PromotionType>(name)).replace("[SPACE]", " ")
    }

    fn has_placeholder(t: &str) -> bool {
        t.as_bytes().windows(3).any(|w| w[0] == b'%' && matches!(w[1], b'd' | b'D' | b's' | b'F') && w[2].is_ascii_digit())
    }

    /// Hellfire is the Infernals' alone: Channeling III says so, and the spell's own help says it
    /// once (the entity audit, F1775).
    #[test]
    fn hellfire_is_said_to_be_the_infernals() {
        let d = ffh_data::global();
        let channeling = of("PROMOTION_CHANNELING3");
        let line = channeling.split(NEWLINE).find(|l| l.contains("Hellfire")).expect("a line for Hellfire");
        let infernal = d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
        let civ = d.text.name(&d.civilizations[infernal].adjective_key);
        assert!(line.contains(&format!("{civ} only")), "{line}");
        let spell = super::super::spell::effects(d, d.t::<SpellType>("SPELL_HELLFIRE"));
        assert_eq!(spell.matches("Can only be used by the").count(), 1, "{spell}");
    }

    /// Auric Ascended, the Avatar's one holder, casts no spell that can be resisted: the promotion
    /// promises nothing about resistance (the entity audit, F1833).
    #[test]
    fn the_avatar_promises_no_resisted_spells() {
        let line = "magic resistance by";
        assert!(!of("PROMOTION_AVATAR").contains(line), "{}", of("PROMOTION_AVATAR"));
        // A caster's promotion has the line.
        assert!(of("PROMOTION_CHANNELING3").contains(line), "{}", of("PROMOTION_CHANNELING3"));
    }

    #[test]
    fn known_promotions_say_what_they_do() {
        let combat1 = of("PROMOTION_COMBAT1");
        for part in ["[ICON_BULLET]+20% Attack", "[ICON_BULLET]+20% Defense", "[ICON_BULLET]+10% Magic (land battles only)", "[ICON_BULLET]+20% Magic defense (land battles only)", "[ICON_BULLET]+5 spell damage outside battles", "Grants the Empower I promotion to summoned units", "Available To: ", "Arcane Units", "Naval Units"] {
            assert!(combat1.contains(part), "{part}: {combat1}");
        }
        // The land fighters have careers instead.
        assert!(!combat1.contains("Recon Units") && !combat1.contains("Melee Units"), "{combat1}");
        // Nothing to choose it after, and no tech.
        assert!(!combat1.contains("Requires"), "{combat1}");
        assert!(combat1.starts_with("[ICON_BULLET]"), "{combat1}");

        let shock = of("PROMOTION_SHOCK");
        assert!(shock.contains("[ICON_BULLET]+40% vs. [LINK=literal]Melee Units[\\LINK]"), "{shock}");
        // Of the old land tree: units start with it or are given it, none chooses it.
        assert!(!shock.contains("Requires") && !shock.contains("Available To"), "{shock}");
        // A requirement is not coloured as unmet: nothing is known of the unit.
        let combat2 = of("PROMOTION_COMBAT2");
        assert!(combat2.contains("Requires Combat I") && !combat2.contains("COLOR_WARNING_TEXT"), "{combat2}");

        // Given, never chosen: no requirements.
        let hero = of("PROMOTION_HERO");
        // (No free XP: a dead hero returns instead, ffh_core::unit::fallen.)
        assert!(!hero.contains("XP per turn"), "{hero}");
        assert!(hero.contains("[ICON_BULLET]Killed: returns to its capital after 15 turns"), "{hero}");
        assert!(hero.contains("[ICON_BULLET]+20% to resist spells"), "{hero}");
        assert!(hero.contains("[ICON_BULLET]In land battles: +1 action in its best row (units of tier 4 or above already have it)"), "{hero}");
        assert!(!hero.contains("Requires") && !hero.contains("Available To"), "{hero}");
        // For no unit combat: no unit chooses it either.
        let medic3 = of("PROMOTION_MEDIC3");
        assert!(medic3.contains("[ICON_BULLET]Heals units in adjacent tiles an extra 20% damage per turn, and once per turn right after a battle"), "{medic3}");
        assert!(medic3.contains("[ICON_BULLET]Allows: Heal") && !medic3.contains("Requires"), "{medic3}");

        // A sphere: its spells, its channeling, its mana.
        let fire1 = of("PROMOTION_FIRE1");
        for part in ["Allows: Blaze (with Channeling I)", "Requires Channeling I[NEWLINE]", "Requires Fire Mana", "Available To: Arcane Units"] {
            assert!(fire1.contains(part), "{part}: {fire1}");
        }
        let fire2 = of("PROMOTION_FIRE2");
        assert!(fire2.contains("[ICON_BULLET]Learned with the Fire sphere at Channeling II"), "{fire2}");
        assert!(!fire2.contains("Requires") && !fire2.contains("Available To"), "{fire2}");
        assert!(fire2.contains("Allows: Fireball"), "{fire2}");

        // A race.
        let elf = of("PROMOTION_ELF");
        for part in ["Race: Elven", "Double Movement in Forest", "+10% Forest Attack", "-25% Resistance to Cold damage", "-20 work rate (a Worker has 100)"] {
            assert!(elf.contains(part), "{part}: {elf}");
        }
        let undead = of("PROMOTION_UNDEAD");
        for part in ["Immune to Death damage", "-50% Resistance to Holy damage", "Immune to Fear", "Units with this promotion are not alive"] {
            assert!(undead.contains(part), "{part}: {undead}");
        }

        // "And" with a group of "or", the same healing everywhere.
        let fear = of("PROMOTION_FEAR");
        assert!(fear.contains("Requires Combat V and (Demon, Undead, or Nightmare)"), "{fear}");
        let march = of("PROMOTION_MARCH");
        assert!(march.contains("[ICON_BULLET]Heals Extra 10% Damage/Turn"), "{march}");
        assert!(!march.contains("Enemy Lands"), "{march}");
        let command4 = of("PROMOTION_COMMAND4");
        assert!(!command4.contains("Requires") && !command4.contains("Available To"), "{command4}");
    }

    /// A sphere's ranks II and III are learned with Channeling: no class picks them.
    #[test]
    fn a_sphere_rank_says_how_it_is_learned() {
        let d = ffh_data::global();
        let mut ranks = 0;
        for &t in d.training_promotions.iter() {
            let Some(first) = d.promotions[t].training.and_then(|x| x.sphere()) else { continue };
            assert!(sphere_rank(d, first).is_none(), "{}", names::name(d, first));
            let mut next = d.promotions[first].promotion_next_level;
            for channeling in ["Channeling II", "Channeling III"] {
                let r = next.expect("a sphere has three ranks");
                let e = effects(d, r);
                assert!(e.ends_with(&format!(" sphere at {channeling}")), "{e}");
                assert!(!e.contains("Requires") && !e.contains("Available To"), "{e}");
                next = d.promotions[r].promotion_next_level;
                ranks += 1;
            }
        }
        assert!(ranks > 0);
        assert!(of("PROMOTION_MIND3").contains("Learned with the Mind sphere at Channeling III"));
        // No unit gains it any more.
        let keen = of("PROMOTION_KEEN_SIGHT");
        assert!(!keen.contains("Requires") && !keen.contains("Available To"), "{keen}");
    }

    /// Ships fight a duel and land units a formation battle: a line only one of them reads says so,
    /// and a crew's bonus is in the ship's strength.
    #[test]
    fn a_stat_only_land_or_ship_battles_read_says_so() {
        for (name, line) in [
            ("PROMOTION_FLANKING1", "[ICON_BULLET]+8 Evasion (land battles only)"),
            ("PROMOTION_FLANKING3", "[ICON_BULLET]+8 Evasion (land battles only)"),
            ("PROMOTION_DRILL1", "[ICON_BULLET]+5 Accuracy (land battles only)"),
            ("PROMOTION_DRILL2", "[ICON_BULLET]+10 Crit (land battles only)"),
            ("PROMOTION_FLANKING3", "[ICON_BULLET]Immune to First Strikes (ship battles only)"),
            ("PROMOTION_BLUR", "[ICON_BULLET]Immune to First Strikes (ship battles only)"),
            // The Airship takes the crews too, and has ratings in place of strength (F1498).
            ("PROMOTION_BUCCANEERS", "[ICON_BULLET]+1 Strength (Airship: +10 Attack and Defense)"),
            ("PROMOTION_SKELETON_CREW", "[ICON_BULLET]-1 Strength (Airship: -10 Attack and Defense)"),
            // Two ship heroes and the Sailor's Dirge start with these (F1624).
            ("PROMOTION_HERO", "[ICON_BULLET]+20% Magic defense (land battles only)"),
            ("PROMOTION_HERO", "[ICON_BULLET]+5 Accuracy (land battles only)"),
            ("PROMOTION_UNDEAD", "[ICON_BULLET]-20% Magic defense (land battles only)"),
            ("PROMOTION_WOUNDED", "[ICON_BULLET]-20% Magic defense (land battles only)"),
            // A land unit's stats have no mark.
            ("PROMOTION_PUPPET", "[ICON_BULLET]-20% Magic defense"),
        ] {
            let t = of(name);
            assert!(t.split(NEWLINE).any(|l| l == line), "{line}: {t}");
        }
        // Only an Assassin, a land unit, gets it.
        assert!(!of("PROMOTION_AERONS_CHOSEN").contains("First Strikes"));
        assert_eq!([ship_strength(10), ship_strength(-10), ship_strength(-5), ship_strength(25)], ["+1", "-1", "-0.5", "+2.5"]);
    }

    /// A land unit takes one card promotion, after its two training choices; ships and the
    /// Homunculus have no career.
    #[test]
    fn a_card_promotion_says_when_it_is_offered() {
        let d = ffh_data::global();
        for name in ["PROMOTION_ABJURER", "PROMOTION_BATTLEMAGE", "PROMOTION_SPELLBREAKER", "PROMOTION_TEMPLAR"] {
            assert!(d.card_promotions.contains(&d.t::<PromotionType>(name)));
            let t = of(name);
            assert!(t.contains("Requires both training choices[NEWLINE]A unit can have only one Wonder promotion"), "{t}");
        }
        for name in ["PROMOTION_LEVIATHAN_HARPOONS", "PROMOTION_HOMUNCULUS_WARD", "PROMOTION_COMBAT1"] {
            let t = of(name);
            assert!(!t.contains("training choices") && !t.contains("Wonder promotion"), "{t}");
        }
    }

    /// The lines that said more, or less, than the rule.
    #[test]
    fn lines_say_no_more_than_the_rule() {
        let d = ffh_data::global();
        // A second promotion a sphere's spell needs, its Channeling aside.
        for name in ["PROMOTION_PRIMARY_ENCHANTMENT", "PROMOTION_SECONDARY_ENCHANTMENT"] {
            let t = of(name);
            assert!(t.contains("Repair (Dwarven only)") && !t.contains("(Channeling"), "{t}");
        }
        // The aura takes it back at the owner's next turn: no chance decides it.
        assert!(!of("PROMOTION_FAIR_WINDS").contains("wearing off"));
        // One effect, one line.
        assert_eq!(of("PROMOTION_UNHOLY_TAINT").matches("of 1 XP per turn").count(), 1);
        assert!(of("PROMOTION_SPELLBREAKER").contains("first strikes from its dispellable promotions for the rest of the battle; damage resistances stay"));
        let mut kit = String::new();
        kit_lines(&mut kit, &d.units[d.t::<UnitType>("UNIT_GRYPHON_RIDER")].kit);
        assert!(kit.contains("its Charge works on any ground") && !kit.contains("bonus"), "{kit}");
    }

    /// Chances, limits, and who a line holds for (the entity audit's F1611 to F1694).
    #[test]
    fn lines_say_their_chances_and_limits() {
        let d = ffh_data::global();
        let says: [(&str, &[&str]); 10] = [
            ("PROMOTION_BATTLEMAGE", &["its damage spells, the magic bolt included, hit with the [KW=KEYWORD_SWEEP]sweep[\\KW] pattern"]),
            ("PROMOTION_CONTINGENCY_STRIKE", &["it casts its damage spell (else the magic bolt) before the first pass"]),
            ("PROMOTION_SPELLBREAKER", &["+100% damage to temporary summoned units (bound summons included) and illusions"]),
            ("PROMOTION_GRAVITY_WELL", &["as a pre-battle hex, while it is in the line at the start, enemy charges are strikes"]),
            ("PROMOTION_CHANNELING1", &["Allows: Create Puppet (Balseraph arcane units only)", "+20% chance of 1 XP per turn (adds up with other promotions), reduced by 1% for each XP the unit has"]),
            ("PROMOTION_CHANNELING2", &["Allows: Summon Sand Lion (Malakim arcane units only)", "Allows: Bless (with Divine, Order only)"]),
            ("PROMOTION_VAMPIRE", &["Allows: Feast (Calabim only)"]),
            ("PROMOTION_FALSE_COLOURS", &["Ends for the whole stack at that battle, or at the end of the turn"]),
            ("PROMOTION_IMMORTAL", &["[ICON_BULLET]When killed: returns to your capital at 25% HP and loses this promotion"]),
            ("PROMOTION_PRIMARY_METAMAGIC", &["+5% MAG, +5 spell damage outside battles, -5% target magic resistance outside battles"]),
        ];
        for (name, parts) in says {
            let t = of(name);
            for part in parts {
                assert!(t.contains(part), "{part}: {t}");
            }
        }
        // (The Whisperer's: a unit's, no promotion's.)
        let mut madness = String::new();
        magic_lines(&mut madness, d, &BattleMagic { presence: Some(Presence::Madness), ..Default::default() });
        assert!(madness.contains("as a pre-battle hex, while"), "{madness}");
        for (name, gives) in [("PROMOTION_ATHAME", "Plagued"), ("PROMOTION_PLAGUE_CARRIER", "Plagued"), ("PROMOTION_DISEASED", "Diseased"), ("PROMOTION_VILE_TOUCH", "Withered")] {
            let t = of(name);
            let chance = d.defines.combat_apply_chance + 1;
            assert!(t.contains(&format!("When it kills: {chance}% chance to give {gives} to each living enemy left on the victim's tile")), "{t}");
            assert!(t.contains(&format!("When it dies: {chance}% chance to give {gives} to its killer, if living")), "{t}");
            assert!(!t.contains("chance of spreading"), "{t}");
        }
        // The secondary choice's ranks give the same three times; the other spheres' ranks give spells only.
        assert_eq!(of("PROMOTION_SECONDARY_METAMAGIC").matches("+5% MAG, +5 spell damage").count(), 3);
        assert!(!of("PROMOTION_SECONDARY_FIRE").contains("outside battles"));
        // A Puppet never casts on the map, nor summons.
        let puppet = of("PROMOTION_PUPPET");
        assert!(!puppet.contains("outside battles") && !puppet.contains("resistance by") && !puppet.contains("summoned units"), "{puppet}");
    }

    #[test]
    fn every_promotion_reads_without_placeholders_and_says_something() {
        let d = ffh_data::global();
        for p in d.promotions.keys() {
            let e = effects(d, p);
            let name = names::name(d, p);
            assert!(!has_placeholder(&e), "{name}: {e}");
            assert!(!e.starts_with(NEWLINE) && !e.contains("TXT_KEY_"), "{name}: {e}");
            // Every promotion says what it does, but for pieces of equipment that do nothing in
            // the data (their buildings and Python do it: the Dragon's Hoard, Syliven's Lyre), and
            // the slot Crown of Brilliance's promotion left, which no unit has.
            let info = &d.promotions[p];
            if e.is_empty() {
                assert!((info.equipment || p == d.t::<PromotionType>("PROMOTION_CROWN_OF_BRILLANCE")) && info.base.help.is_empty(), "{name} says nothing");
            }
        }
    }

    #[test]
    #[ignore]
    fn print_samples() {
        for name in ["PROMOTION_COMBAT1", "PROMOTION_SHOCK", "PROMOTION_HERO", "PROMOTION_FIRE1", "PROMOTION_ELF", "PROMOTION_FEAR", "PROMOTION_MARCH", "PROMOTION_COMMAND4"] {
            println!("{name}:\n{}\n", of(name));
        }
    }
}
