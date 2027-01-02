//! What a unique improvement does, as Civ4 markup for the page (`effects` on the unique
//! `ImprovementType` entries of `data`, on the mana nodes, and on the others whose rules no other
//! field tells, as the Fort's: `view/data.rs`; the map tooltip shows it).
//!
//! First the lines of C++ `CvGameTextMgr::setImprovementHelp` that describe a placed improvement
//! (its yields and those techs add, defence, happiness, heal rate, the strength it gives around
//! it, visibility, the barbarians it spawns and its XML help; not what concerns building it or its
//! upgrade), then
//! what FFH2 does in Python and never describes: the resource it puts on its plot, the spells cast
//! on it and its on-move and at-range callbacks. Those descriptions are written here from the
//! ports in `ffh-core/src/ffh/`; a test checks that every callback a unique improvement's XML
//! names has one (or is listed as having nothing to say), so a new one is not left out silently.

use ffh_data::*;

use crate::names;
use crate::view::help::{one_line, txt, Arg};

/// What a Python callback named by a unique improvement, or by a spell cast on one, does:
/// `Some(line)`, `Some("")` when there is nothing to say (worldbuilder scenarios only), `None` for
/// a callback not listed here.
fn python_effect(name: &str) -> Option<&'static str> {
    Some(match name {
        // `at_range_guardian`: once, while the plot is empty, for a non-barbarian unit.
        "atRangeGuardian" => "[ICON_BULLET]Three Gargoyles awaken when a unit first comes next to it (not in the game's first 20 turns)",
        // `on_move_letum_frigus`: human players only, then the plot's Python is off.
        "onMoveLetumFrigus" => "[ICON_BULLET]Your first unit to enter it brings the Letum Frigus event, once per game (Illians: may gain the Aggressive trait; Amurites: may start a Golden Age; others: no effect)",
        // `on_move_maelstrom`: `rand(100) <= 25` sinks; else an ocean plot, unowned first, damage 25.
        "onMoveMaelstrom" => "[ICON_BULLET]A ship that enters it sinks (26%) or is flung to a random ocean tile at 75% health",
        // The improvement's help names all four cures.
        "onMovePoolOfTears" => "",
        // `spell_explore_lair_epic`: `rand(100) + level < 54` is a big bad result, else a big good one
        // (`lair_destroy_chance` 100).
        "spellExploreLairEpic" => "a unit here may explore it: a great danger, or a great reward that destroys the site (54% danger, 1% less per level of the unit)",
        // `spellSacrificePyre`: `TXT_KEY_SPELL_SACRIFICE_PYRE_HELP` in one sentence.
        "spellSacrificePyre" => "the unit gives its life for a Ring of Flames and a Fire Elemental (seven for a world unit)",
        "onMoveMirrorOfHeaven" => "",
        _ => return None,
    })
}

/// The name of a Python call (`onMoveMaelstrom(pCaster, pPlot)` -> `onMoveMaelstrom`).
fn call_name(src: &str) -> &str {
    src.split('(').next().unwrap_or("").trim()
}

/// Whether improvement `i` connects a mana sphere's resource (a node, or a unique site holding
/// mana): the mana on its plot counts without the sphere's technology (`plot_land_mana`).
pub fn connects_mana(d: &GameData, i: ImprovementType) -> bool {
    d.bonuses.keys().any(|b| d.bonuses[b].tech_free.is_some() && d.improvements[i].improvement_bonus[b].bonus_trade)
}

/// The effects of improvement `i` (Civ4 markup, lines joined by `[NEWLINE]`; empty when there are
/// none). Written for the unique improvements: the callbacks of others may go undescribed.
pub fn effects(d: &GameData, i: ImprovementType) -> String {
    const YIELD_ICONS: [&str; YieldType::NUM] = ["[ICON_FOOD]", "[ICON_PRODUCTION]", "[ICON_COMMERCE]"];
    let info = &d.improvements[i];
    let mut lines: Vec<String> = Vec::new();
    // `setYieldChangeHelp` on the title line ("Mirror of Heaven, +3⚒"): a line of its own here.
    let yields = |change: &[i32; YieldType::NUM]| -> String {
        let parts: Vec<String> = (0..YieldType::NUM).filter(|&y| change[y] != 0).map(|y| format!("{:+}{}", change[y], YIELD_ICONS[y])).collect();
        parts.join(", ")
    };
    let base = yields(&info.yield_change);
    if !base.is_empty() {
        lines.push(format!("[ICON_BULLET]{base}"));
    }
    // What a river beside it (the Lumbermill) and irrigation (the Farm) add.
    for (change, when) in [(&info.river_side_yield_change, "next to a river"), (&info.irrigated_yield_change, "if irrigated")] {
        let more = yields(change);
        if !more.is_empty() {
            lines.push(format!("[ICON_BULLET]{more} {when}"));
        }
    }
    // What techs add to it, one line a tech.
    for (t, change) in info.tech_yield_changes.iter_enumerated() {
        let more = yields(change);
        if !more.is_empty() {
            lines.push(format!("[ICON_BULLET]{more} with {}", names::display(d, t)));
        }
    }
    if info.defense_modifier != 0 {
        // `combat_plot_defense_terms`: ships' duels count it, a formation battle does not, and a
        // missile does (docs/ENGAGEMENTS.md, "A and Dv per hit").
        // No ship stands on a Causeway (`land_bridge`), and every attack onto it is a duel, as on
        // any water (`Game::engage_applies`).
        let key = match (info.land_bridge, info.water) {
            (true, _) => "TXT_KEY_IMPROVEMENT_DEFENSE_MODIFIER_LAND_BRIDGE",
            (_, true) => "TXT_KEY_IMPROVEMENT_DEFENSE_MODIFIER_WATER",
            _ => "TXT_KEY_IMPROVEMENT_DEFENSE_MODIFIER",
        };
        lines.push(txt(d, key, &[Arg::N(info.defense_modifier)]));
    }
    if info.happiness != 0 {
        let icon = if info.happiness > 0 { "[ICON_HAPPY]" } else { "[ICON_UNHAPPY]" };
        lines.push(txt(d, "TXT_KEY_MISC_ICON_CHANGE_NEARBY_CITIES", &[Arg::N(info.happiness.abs()), Arg::S(icon)]));
    }
    if info.acts_as_city {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_DEFENSE_MODIFIER_EXTRA", &[]));
    }
    if info.feature_growth_probability > 0 {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_MORE_GROWTH", &[]));
    } else if info.feature_growth_probability < 0 {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_LESS_GROWTH", &[]));
    }
    if info.unique {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_UNIQUE", &[]));
    }
    if let Some(c) = info.prereq_civilization {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_PREREQ_CIVILIZATION", &[Arg::S(&names::display(d, c))]));
    }
    if info.heal_rate_change != 0 {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_HEAL_RATE_CHANGE", &[Arg::N(info.heal_rate_change)]));
    }
    if info.range_defense_modifier != 0 {
        lines.push(txt(
            d,
            "TXT_KEY_IMPROVEMENT_RANGE_DEFENSE_MODIFIER",
            &[Arg::N(info.range_defense_modifier), Arg::N(info.range)],
        ));
    }
    if info.visibility_change != 0 {
        lines.push(txt(d, "TXT_KEY_IMPROVEMENT_VISIBILITY_CHANGE", &[Arg::N(info.visibility_change)]));
    }
    // A great-person card's key (docs/CARDS.md): the Trench.
    if info.engagement_attacker_first_round_percent != 0 {
        let when = if d.defines.engagement_rounds > 1 { " in round 1" } else { "" };
        lines.push(format!("[ICON_BULLET]In battles on this tile: the attacker's hits{when} deal {}%", info.engagement_attacker_first_round_percent));
    }
    // A great-person card's key (docs/CARDS.md): the Cairn.
    if info.engagement_defense != 0 {
        lines.push(format!("[ICON_BULLET]In battles on this tile: {} DEF for the defender's units", ffh_core::engagement::stats::points_change(info.engagement_defense * 10)));
    }
    if let Some(u) = info.spawn_unit_type {
        // This game's bands (docs/BARBARIANS.md): a lair of non-animals spawns a Band; an animal
        // lair one animal at a time, as in FFH2.
        let key = if d.units[u].animal { "TXT_KEY_IMPROVEMENT_SPAWN_UNIT_TYPE" } else { "TXT_KEY_IMPROVEMENT_SPAWN_BAND" };
        lines.push(txt(d, key, &[Arg::S(&names::display(d, u))]));
    }
    // This game's (docs/MAPGEN.md, "Start dens"): `unit_set_xy` pays it.
    if info.clear_gold > 0 {
        lines.push(format!("[ICON_BULLET]Clearing it: +{} [ICON_GOLD]", info.clear_gold));
    }
    if !info.base.help.is_empty() {
        let help = names::text(d, &info.base.help);
        if help != info.base.help && !help.trim().is_empty() {
            lines.push(help.to_string());
        }
    }

    // This game's cards (docs/CARDS.md, `ffh_core::ffh::cards::map_rules`).
    if info.land_bridge {
        lines.push("[ICON_BULLET]Built next to land. Land units move onto and over it as over land; ships cannot enter it".to_string());
    }
    if info.canal {
        lines.push("[ICON_BULLET]Built next to water or another canal. Ships can enter it, unless it is in the land of a civ at war with them; ships in it cannot defend it".to_string());
    }
    if info.enemy_city_adjacent {
        lines.push("[ICON_BULLET]Built only next to a city of a civ or the barbarians, if you are in a full war with them (not a [KW=KEYWORD_RAID_WAR]raid war[\\KW]), and then also in their land".to_string());
    }
    if info.requires_route {
        lines.push("[ICON_BULLET]Built only on a tile with a road".to_string());
    }
    if let Some(t) = info.city_heal_tech {
        lines.push(format!("[ICON_BULLET]Units of the civ that knows {} heal here as in a city of their own", names::display(d, t)));
    }
    // Not in FFH2: the Trading Post card (docs/CARDS.md).
    if info.claim_range > 0 {
        lines.push("[ICON_BULLET]Built only outside all borders, barbarian borders included".to_string());
    }
    if info.min_city_distance > 0 {
        lines.push(format!("[ICON_BULLET]Built only {} tiles or more from every city", info.min_city_distance));
    }
    if info.claim_range > 0 {
        let plots = (2 * info.claim_range + 1) * (2 * info.claim_range + 1) - 1;
        lines.push(format!("[ICON_BULLET]Its tile and the {plots} tiles around it (land only) are its builder's territory, whatever the culture, until it is pillaged"));
    }

    // Not in FFH2 (`tech_research_bonus`, applied by `player_calculate_research_modifier`).
    if let Some(t) = info.tech_research_bonus.filter(|_| info.tech_research_percent > 0) {
        lines.push(format!("[ICON_BULLET]Inside your borders: {:+}% [ICON_RESEARCH] on {}", info.tech_research_percent, names::display(d, t)));
    }

    // FFH2 says nothing of the rest. C++ `CvPlot::setImprovementType` puts the bonus on the plot.
    if let Some(b) = info.bonus_convert {
        lines.push(format!("[ICON_BULLET]Provides {}", names::display(d, b)));
    }
    // This game's (docs/PORTING.md, "Mana needs no node"; `Game::plot_land_mana`).
    if connects_mana(d, i) {
        let mut line = "[ICON_BULLET]The mana on its tile counts without the sphere's technology".to_string();
        // (Fire and Death count for nobody without their `tech_city_trade`.)
        if let Some(t) = d.bonuses.keys().filter(|&b| d.bonuses[b].tech_free.is_some() && info.improvement_bonus[b].bonus_trade).find_map(|b| d.bonuses[b].tech_city_trade) {
            line.push_str(&format!(", once you know {}", names::display(d, t)));
        }
        lines.push(line);
    }
    for s in d.spells.keys().filter(|&s| d.spells[s].improvement_prereq == Some(i)) {
        let spell = &d.spells[s];
        let mut line = format!("[ICON_BULLET]{}", names::display(d, s));
        if let Some(p) = spell.promotion_prereq1 {
            line.push_str(&format!(" ({} units)", names::display(d, p)));
        }
        let what = match python_effect(call_name(&spell.py_result)) {
            Some(e) => e.to_string(),
            None if spell.base.help.is_empty() => String::new(),
            None => one_line(names::text(d, &spell.base.help)),
        };
        if !what.is_empty() {
            line.push_str(": ");
            line.push_str(&what);
        }
        lines.push(line);
    }
    for call in [&info.python_on_move, &info.python_at_range] {
        if let Some(e) = python_effect(call_name(call)).filter(|e| !e.is_empty()) {
            lines.push(e.to_string());
        }
    }
    // `ev_improvement_built` (the minimum level to enter is the plot's, in the `plot` query) and
    // Brigit's `postCombatBrigitHeld`.
    if names::name(d, i) == "IMPROVEMENT_RING_OF_CARCER" {
        lines.push("[ICON_BULLET]Brigit is held prisoner here: the unit that enters captures her and breaks the Ring".to_string());
    }
    lines.join("[NEWLINE]")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> &'static GameData {
        ffh_data::global()
    }

    fn effects_of(name: &str) -> String {
        let d = data();
        effects(d, d.t::<ImprovementType>(name))
    }

    #[test]
    fn every_callback_of_a_unique_improvement_is_described() {
        let d = data();
        let unique = |i: Option<ImprovementType>| i.is_some_and(|i| d.improvements[i].unique);
        for i in d.improvements.keys().filter(|&i| unique(Some(i))) {
            let info = &d.improvements[i];
            for call in [&info.python_on_move, &info.python_at_range] {
                let name = call_name(call);
                assert!(name.is_empty() || python_effect(name).is_some(), "{}: describe {name} in python_effect", names::name(d, i));
            }
        }
        for s in d.spells.keys() {
            let spell = &d.spells[s];
            if unique(spell.improvement_prereq) && spell.base.help.is_empty() {
                let name = call_name(&spell.py_result);
                assert!(python_effect(name).is_some(), "{}: describe {name} in python_effect", names::name(d, s));
            }
        }
    }

    #[test]
    fn unique_improvements_say_what_they_do() {
        let d = data();
        for i in d.improvements.keys().filter(|&i| d.improvements[i].unique) {
            let e = effects(d, i);
            // More than "World Improvement".
            assert!(e.matches("[ICON_BULLET]").count() >= 2, "{}: {e}", names::name(d, i));
            assert!(!e.as_bytes().windows(3).any(|w| w[0] == b'%' && w[1].is_ascii_alphabetic() && w[2].is_ascii_digit()), "{}: {e}", names::name(d, i));
        }
        let mirror = effects_of("IMPROVEMENT_MIRROR_OF_HEAVEN");
        assert!(mirror.starts_with("[ICON_BULLET]+3[ICON_PRODUCTION][NEWLINE]"), "{mirror}");
        for part in ["+25% Tile Defense", "+1[ICON_HAPPY] in nearby cities", "+6 to unit visibility range", "World Improvement", "Provides "] {
            assert!(mirror.contains(part), "{part}: {mirror}");
        }
        assert!(effects_of("IMPROVEMENT_ODIOS_PRISON").contains("+25% defense to its owner's cities and ships within 3 tiles"));
        // Which attacks the defense is for, and where it is lost (the audit's F1671 and F1672).
        let fort = effects_of("IMPROVEMENT_FORT");
        for part in ["+10% Tile Defense, only against missiles", "+5% defense to its owner's cities and ships within 1 tile, and to its owner's land units there only against missiles", "in another civilization's land (except a vassal's)"] {
            assert!(fort.contains(part), "{part}: {fort}");
        }
        assert!(effects_of("IMPROVEMENT_PIRATE_COVE").contains("+10% Tile Defense for ships, and for land units only against missiles"));
        // No ship enters a Causeway, and every attack onto it is a duel, which counts its defense
        // (the entity audit, F1784, F1823).
        let causeway = effects_of("IMPROVEMENT_CAUSEWAY");
        assert!(causeway.contains("+50% Tile Defense. None in another civilization's waters (except a vassal's)"), "{causeway}");
        for part in ["missiles", "for ships", "In battles on this tile"] {
            assert!(!causeway.contains(part), "{part}: {causeway}");
        }
        let maelstrom = effects_of("IMPROVEMENT_MAELSTROM");
        assert!(maelstrom.contains("sinks (26%)"), "{maelstrom}");
        let pool = effects_of("IMPROVEMENT_POOL_OF_TEARS");
        assert!(pool.contains("Cures Plague") && pool.contains("Cures Withered") && pool.contains("+50% heal rate"), "{pool}");
        assert_eq!(pool.matches("Cures Withered").count(), 1, "{pool}");
        let pyre = effects_of("IMPROVEMENT_PYRE_OF_THE_SERAPHIC");
        assert!(pyre.contains("Explore Lair: a unit here may explore it") && pyre.contains("Fire Elemental"), "{pyre}");
        let pines = effects_of("IMPROVEMENT_SEVEN_PINES");
        assert!(pines.contains("Forces peace") && !pines.contains("Armageddon Counter"), "{pines}");
        assert!(effects_of("IMPROVEMENT_RING_OF_CARCER").contains("the unit that enters captures her and breaks the Ring"));
    }

    /// The yields techs add to a unique improvement are told, tech by tech.
    #[test]
    fn unique_improvements_tell_the_yields_techs_add() {
        let d = data();
        for (name, lines) in [
            ("IMPROVEMENT_YGGDRASIL", ["+2[ICON_FOOD] with Way of the Forests", "+2[ICON_FOOD] with Commune with Nature"]),
            ("IMPROVEMENT_DRAGON_BONES", ["+2[ICON_COMMERCE] with Trade", "+2[ICON_COMMERCE] with Construction"]),
            ("IMPROVEMENT_REMNANTS_OF_PATRIA", ["+2[ICON_PRODUCTION] with Education", "+2[ICON_PRODUCTION] with Taxation"]),
        ] {
            let e = effects_of(name);
            for line in lines {
                assert!(e.split("[NEWLINE]").any(|l| l == format!("[ICON_BULLET]{line}")), "{name}: {line}: {e}");
            }
        }
        for i in d.improvements.keys().filter(|&i| d.improvements[i].unique) {
            let techs = d.improvements[i].tech_yield_changes.iter().filter(|y| y.iter().any(|&v| v != 0)).count();
            assert_eq!(effects(d, i).matches("] with ").count(), techs, "{}", names::name(d, i));
        }
    }

    /// The epic sites say that their reward destroys them, Letum Frigus whom its choices are for,
    /// and Siege Lines which war they need.
    #[test]
    fn improvements_tell_their_conditions_and_costs() {
        for name in ["IMPROVEMENT_AIFON_ISLE", "IMPROVEMENT_BRADELINES_WELL", "IMPROVEMENT_BROKEN_SEPULCHER", "IMPROVEMENT_PYRE_OF_THE_SERAPHIC"] {
            let e = effects_of(name);
            assert!(e.contains("a great reward that destroys the site"), "{name}: {e}");
        }
        let letum = effects_of("IMPROVEMENT_LETUM_FRIGUS");
        for part in ["Illians: may gain the Aggressive trait", "Amurites: may start a Golden Age", "others: no effect"] {
            assert!(letum.contains(part), "{part}: {letum}");
        }
        let lines = effects_of("IMPROVEMENT_SIEGE_LINES");
        assert!(lines.contains("full war") && lines.contains("not a [KW=KEYWORD_RAID_WAR]raid war") && lines.contains("barbarians"), "{lines}");
    }

    /// A mana node (the Wellspring places one; no unit builds it) says that its mana counts
    /// without the sphere's technology, and nothing of building it.
    #[test]
    fn mana_nodes_say_their_mana_counts() {
        let d = data();
        let nodes: Vec<ImprovementType> = d.improvements.keys().filter(|&i| names::name(d, i).starts_with("IMPROVEMENT_MANA_") && connects_mana(d, i)).collect();
        assert_eq!(nodes.len(), 17, "the 17 spheres' nodes");
        for i in nodes {
            let e = effects(d, i);
            assert!(e.contains("[ICON_BULLET]The mana on its tile counts without the sphere's technology"), "{}: {e}", names::name(d, i));
            assert!(!e.to_lowercase().contains("build"), "{}: {e}", names::name(d, i));
        }
        // Fire and Death wait for a technology all the same (the entity audit, F1588).
        let once = "counts without the sphere's technology, once you know Knowledge of the Ether";
        for (name, waits) in [
            ("IMPROVEMENT_PYRE_OF_THE_SERAPHIC", true),
            ("IMPROVEMENT_BROKEN_SEPULCHER", true),
            ("IMPROVEMENT_MANA_FIRE", true),
            ("IMPROVEMENT_MANA_DEATH", true),
            ("IMPROVEMENT_MIRROR_OF_HEAVEN", false),
            ("IMPROVEMENT_MANA_LIFE", false),
        ] {
            let e = effects_of(name);
            assert!(e.contains("counts without the sphere's technology") && e.contains(once) == waits, "{name}: {e}");
        }
        assert!(!effects_of("IMPROVEMENT_MINE").contains("mana"));
    }

    /// A start den (docs/MAPGEN.md, "Start dens") says what it spawns and what clearing it pays,
    /// from the data.
    #[test]
    fn dens_say_what_clearing_pays() {
        let d = data();
        for name in ["IMPROVEMENT_LION_DEN", "IMPROVEMENT_BEAR_DEN"] {
            let info = &d.improvements[d.t::<ImprovementType>(name)];
            let e = effects_of(name);
            assert!(e.contains(&format!("Clearing it: +{} [ICON_GOLD]", info.clear_gold)) && info.clear_gold > 0, "{name}: {e}");
            assert!(e.contains("Spawns "), "{name}: {e}");
        }
    }
}
