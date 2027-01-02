//! The static data tables (`data`, design §4.7): one array per named kind (every info table,
//! GlobalTypes list and hard-coded C++ enum of [`crate::names::KINDS`]), indexed like the
//! protocol's type indices. Each entry is `{type, name}`; info-table entries add the help,
//! strategy and pedia texts (Civ4 markup kept, `null` when the text is missing) and the
//! gameplay fields the renderer and the screens need for the main tables, and `effects`: what an
//! entry does, as Civ4 markup ([`crate::view::help::effects_of`]; unique improvements:
//! [`crate::view::improvement_help`]), and `reminders`: its keywords' reminder texts
//! ([`crate::view::keywords`]), shown beside its rules text. Built once.

use std::sync::OnceLock;

use ffh_core::unit::training::promotion_pick_combats;
use ffh_data::*;

use crate::json::Json;
use crate::names::{self, KINDS};

/// Text of a key as `gDLL->getText(key)` gives it (`%%` is a percent sign: "a 5% defensive
/// bonus"), or `null` when the key is empty or has no text.
fn text(d: &GameData, key: &str) -> Json {
    if key.is_empty() {
        return Json::Null;
    }
    let t = names::text(d, key);
    if t == key {
        Json::Null
    } else {
        Json::from(crate::view::help::fill(t, &[]))
    }
}

/// A name without its hyperlinks: the builds' texts link their improvement ("Build a
/// [LINK=IMPROVEMENT_FARM]Farm[\LINK]"), which reads as "Build a Farm" where names are plain text.
fn unlinked(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        let tag = &rest[i..];
        let end = tag.find(']').map(|j| j + 1);
        match end {
            Some(j) if tag.starts_with("[LINK=") || tag.starts_with("[\\LINK]") => rest = &tag[j..],
            _ => {
                out.push('[');
                rest = &tag[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn yields(y: &[i32; YieldType::NUM]) -> Json {
    Json::from(y.to_vec())
}

/// The gameplay fields of entry `i` of the table `kind`.
fn fields(d: &GameData, kind: &str, i: usize, j: &mut Json) {
    match kind {
        "TerrainType" => {
            let t = &d.terrains[TerrainType::from_usize(i)];
            j.set("yields", yields(&t.yield_));
            j.set("movement_cost", t.movement_cost);
            j.set("defense", t.defense_modifier);
            j.set("water", t.water);
            j.set("impassable", t.impassable);
            // This game's cards' terrains (docs/CARDS.md): the Sky Falls' Crater.
            let mut effects = Vec::new();
            if t.no_improvement {
                effects.push("[ICON_BULLET]No improvement can be built here (routes can)");
            }
            if t.unworkable {
                effects.push("[ICON_BULLET]Cities cannot work this tile");
            }
            if !effects.is_empty() {
                j.set("effects", effects.join("[NEWLINE]"));
            }
        }
        "FeatureType" => {
            let f = &d.features[FeatureType::from_usize(i)];
            j.set("yields", yields(&f.yield_change));
            j.set("movement_cost", f.movement_cost);
            j.set("defense", f.defense_modifier);
        }
        "BonusType" => {
            let b = &d.bonuses[BonusType::from_usize(i)];
            j.set("yields", yields(&b.yield_change));
            j.set("class", Json::opt_idx(b.bonus_class_type));
            j.set("tech_reveal", Json::opt_idx(b.tech_reveal));
            j.set("tech_trade", Json::opt_idx(b.tech_city_trade));
            // A mana sphere's technology, from which it counts for the owner of its plot
            // (docs/PORTING.md, "Mana needs no node").
            j.set("tech_free", Json::opt_idx(b.tech_free));
            j.set("health", b.health);
            j.set("happiness", b.happiness);
        }
        "ImprovementType" => {
            let m = &d.improvements[ImprovementType::from_usize(i)];
            j.set("yields", yields(&m.yield_change));
            // What a river beside it (the Lumbermill) and irrigation (the Farm) add.
            for (key, change) in [("river_yields", &m.river_side_yield_change), ("irrigated_yields", &m.irrigated_yield_change)] {
                if change.iter().any(|&v| v != 0) {
                    j.set(key, yields(change));
                }
            }
            j.set("defense", m.defense_modifier);
            j.set("upgrade", Json::opt_idx(m.improvement_upgrade));
            j.set("upgrade_time", m.upgrade_time);
            j.set("water", m.water);
            // Land units walk on it as on land (the Causeway).
            if m.land_bridge {
                j.set("land_bridge", true);
            }
            // The only civilization whose land grows into it (the Enclave).
            if let Some(c) = m.prereq_civilization {
                j.set("civ", Json::idx(c));
            }
            j.set("permanent", m.permanent);
            j.set("unique", m.unique);
            let bonuses: Vec<Json> = m
                .improvement_bonus
                .iter_enumerated()
                .filter(|(_, info)| info.bonus_makes_valid || info.bonus_trade)
                .map(|(b, _)| Json::idx(b))
                .collect();
            if !bonuses.is_empty() {
                j.set("bonuses", Json::Arr(bonuses));
            }
            if let Some(bc) = m.bonus_convert {
                j.set("bonus_convert", Json::idx(bc));
            }
            let tech_yields: Vec<Json> = m
                .tech_yield_changes
                .iter_enumerated()
                .filter(|(_, y)| y.iter().any(|&v| v != 0))
                .map(|(t, _)| Json::idx(t))
                .collect();
            if !tech_yields.is_empty() {
                j.set("tech_yields", Json::Arr(tech_yields));
            }
            // (This game's cards' improvements too: what their rules do, docs/CARDS.md.)
            let card = m.land_bridge || m.canal || m.enemy_city_adjacent || m.requires_route || m.city_heal_tech.is_some() || m.claim_range > 0 || m.min_city_distance > 0;
            // What a lair spawns (a Band: docs/BARBARIANS.md); what clearing a den pays
            // (docs/MAPGEN.md, "Start dens").
            // A mana node (the Wellspring's; docs/PORTING.md, "Mana needs no node"): its mana counts
            // without the sphere's technology.
            let node = crate::view::improvement_help::connects_mana(d, ImprovementType::from_usize(i));
            // What no other field tells of the Fort's and the Pirate Cove's lines, a Tower, Penguins,
            // the Cairn, the Trench, the Enclave, the Lumbermill and the Farm.
            let untold = m.range_defense_modifier != 0 || m.heal_rate_change != 0 || m.visibility_change != 0 || m.happiness != 0 || m.acts_as_city;
            let untold = untold || m.engagement_defense != 0 || m.engagement_attacker_first_round_percent != 0 || m.prereq_civilization.is_some();
            let untold = untold || m.river_side_yield_change.iter().chain(&m.irrigated_yield_change).any(|&v| v != 0);
            if m.unique || card || node || untold || m.clear_gold > 0 || m.spawn_unit_type.is_some() {
                j.set("effects", crate::view::improvement_help::effects(d, ImprovementType::from_usize(i)));
            }
        }
        "RouteType" => {
            let r = &d.routes[RouteType::from_usize(i)];
            j.set("yields", yields(&r.yield_change));
            j.set("movement_cost", r.movement_cost);
            j.set("value", r.value);
        }
        "UnitClassType" => {
            let uc = &d.unit_classes[UnitClassType::from_usize(i)];
            j.set("default_unit", Json::opt_idx(uc.default_unit_index));
            if ffh_core::utils::is_world_unit_class(d, UnitClassType::from_usize(i)) {
                j.set("world", true);
            }
        }
        "BuildingClassType" => {
            let bc = &d.building_classes[BuildingClassType::from_usize(i)];
            j.set("default_building", Json::opt_idx(bc.default_building_index));
            j.set("max_global", bc.max_global_instances);
            j.set("max_player", bc.max_player_instances);
        }
        "UnitType" => {
            let u = &d.units[UnitType::from_usize(i)];
            j.set("class", Json::opt_idx(u.unit_class_type));
            // Its attack and defence in battle (a ship's or aircraft's ratings), its rating
            // (docs/UNIT_STATS.md, "Ratings"), and a ship's strength (land units have none).
            let battle = u.stats.is_some();
            j.set("attack", if battle { u.battle_stats[0] } else { u.attack_rating() });
            j.set("defense", if battle { u.battle_stats[1] } else { u.defense_rating() });
            j.set("rating", u.rating());
            if u.stats.is_none() {
                j.set("strength", u.strength);
                j.set("strength_defense", u.strength_defense);
            }
            j.set("moves", u.moves);
            j.set("cost", u.production_cost);
            j.set("domain", Json::opt_idx(u.domain_type));
            j.set("unit_combat", Json::opt_idx(u.unit_combat_type));
            j.set("tech", Json::opt_idx(u.prereq_and_tech));
            if !u.prereq_and_techs.is_empty() {
                j.set("prereq_techs", Json::Arr(u.prereq_and_techs.iter().map(|&p| Json::idx(p)).collect()));
            }
            if let Some(bc) = u.prereq_building_class {
                j.set("prereq_building_class", Json::idx(bc));
            }
            if let Some(bl) = u.prereq_building {
                j.set("prereq_building", Json::idx(bl));
            }
            let mut bonuses: Vec<Json> = Vec::new();
            if let Some(b) = u.prereq_and_bonus {
                bonuses.push(Json::idx(b));
            }
            for &b in &u.prereq_or_bonuses {
                if u.prereq_and_bonus != Some(b) {
                    bonuses.push(Json::idx(b));
                }
            }
            if !bonuses.is_empty() {
                j.set("prereq_bonuses", Json::Arr(bonuses));
            }
            if let Some(r) = u.prereq_religion.or(u.state_religion).or(u.religion_type) {
                j.set("religion", Json::idx(r));
            }
            j.set("tier", u.tier);
            if u.no_experience {
                j.set("no_experience", true);
            }
            if u.no_promotions {
                j.set("no_promotions", true);
            }
            // Nothing in the game gives it: the inspector's lists leave it out.
            if u.unobtainable {
                j.set("hidden", true);
            }
            // A recruit preview has no live unit yet. An innate race (e.g. a Centaur)
            // takes precedence over the civilization's default, just as at unit creation.
            if let Some(race) = u.free_promotions.keys().find(|&p| u.free_promotions[p] && d.promotions[p].race) {
                j.set("race", Json::idx(race));
            }
            if d.engage_rows(UnitType::from_usize(i)).iter().any(|r| r.kind == ActionKind::Heal) {
                j.set("healer", true);
            }
            j.set("found", u.found);
            j.set("worker", u.builds.iter().any(|&b| b));
            // The unit card (`view::unit_card`, `view::help::unit::card`): a fresh unit's battle
            // sheet (land units that fight), its free promotions, the spells of its ability lines,
            // the units it upgrades to and its help's lines in labelled groups.
            let t = UnitType::from_usize(i);
            if let Some(b) = crate::view::unit_card::type_battle(d, t) {
                j.set("battle", b);
            }
            j.set("free_promotions", Json::Arr(u.free_promotions.iter_enumerated().filter(|(_, &x)| x).map(|(p, _)| Json::idx(p)).collect()));
            let card = crate::view::help::unit::card(d, t);
            j.set("abilities", Json::Arr(card.abilities.iter().map(|&s| Json::idx(s)).collect()));
            j.set("upgrades_to", Json::Arr(card.upgrades_to.iter().map(|&x| Json::idx(x)).collect()));
            // Nothing upgrades to it (the golems): state.js `ownUpgrades` leaves it out.
            if u.disable_upgrade_to {
                j.set("disable_upgrade_to", true);
            }
            // The civilization whose units it upgrades to, whoever owns it (the Centaur's Kuriotates).
            if let Some(c) = u.upgrade_civ {
                j.set("upgrade_civ", Json::idx(c));
            }
            j.set(
                "sections",
                Json::Arr(
                    card.sections
                        .into_iter()
                        .map(|(s, lines)| crate::jobj! { "key" => s.key(), "title" => s.title(), "lines" => Json::Arr(lines.into_iter().map(Json::from).collect()) })
                        .collect(),
                ),
            );
        }
        "BuildingType" => {
            let b = &d.buildings[BuildingType::from_usize(i)];
            j.set("class", Json::opt_idx(b.building_class_type));
            j.set("cost", b.production_cost);
            j.set("tech", Json::opt_idx(b.prereq_and_tech));
            let extra_techs: Vec<Json> = b.prereq_and_techs.iter().filter_map(|&t| t.map(Json::idx)).collect();
            if !extra_techs.is_empty() {
                j.set("prereq_techs", Json::Arr(extra_techs));
            }
            if let Some(ot) = b.obsolete_tech {
                j.set("obsolete_tech", Json::idx(ot));
            }
            let needed: Vec<Json> = b.building_class_needed_in_city.iter_enumerated().filter(|(_, &v)| v).map(|(bc, _)| Json::idx(bc)).collect();
            if !needed.is_empty() {
                j.set("prereq_building_classes", Json::Arr(needed));
            }
            if let Some(fb) = b.free_building_class {
                j.set("free_building_class", Json::idx(fb));
            }
            if let Some(fp) = b.free_promotion {
                j.set("free_promotion", Json::idx(fp));
            }
            // The resources it provides: up to three (a palace's).
            let mut provides: Vec<BonusType> = Vec::new();
            for x in [b.free_bonus, b.free_bonus2, b.free_bonus3].into_iter().flatten() {
                if !provides.contains(&x) {
                    provides.push(x);
                }
            }
            if !provides.is_empty() {
                j.set("free_bonuses", Json::Arr(provides.into_iter().map(Json::idx).collect()));
            }
            if let Some(pb) = b.prereq_and_bonus {
                j.set("prereq_bonus", Json::idx(pb));
            }
            // Or some of several: how many (the lesser towers' mana).
            let some_of: Vec<Json> = b.prereq_or_bonuses.iter().flatten().map(|&x| Json::idx(x)).collect();
            if !some_of.is_empty() {
                j.set("prereq_bonuses", Json::Arr(some_of));
                j.set("prereq_bonuses_needed", b.prereq_or_bonuses_needed);
            }
            if let Some(r) = b.prereq_religion.or(b.state_religion).or(b.religion_type) {
                j.set("religion", Json::idx(r));
            }
            if let Some(bc) = b.building_class_type {
                let bci = &d.building_classes[bc];
                let wonder = if bci.max_global_instances == 1 {
                    1
                } else if bci.max_player_instances == 1 {
                    2
                } else {
                    0
                };
                if wonder > 0 {
                    j.set("wonder", wonder);
                }
            }
        }
        "TechType" => {
            let t = &d.techs[TechType::from_usize(i)];
            j.set("cost", t.research_cost);
            if !t.disable && t.card.is_none() {
                j.set("quote", text(d, &format!("TXT_KEY_{}_QUOTE", t.base.type_)));
            }
            // A great person's card (docs/CARDS.md): its suit, band, alignment and faith.
            j.set("card", t.card.as_ref().map(|c| crate::jobj! { "suit" => Json::idx(c.suit), "band" => c.band, "alignment" => Json::opt_idx(c.alignment), "religion" => Json::opt_idx(c.religion) }));
            j.set("and", Json::Arr(t.prereq_and_techs.iter().map(|&p| Json::idx(p)).collect()));
            j.set("or", Json::Arr(t.prereq_or_techs.iter().map(|&p| Json::idx(p)).collect()));
            if let Some(r) = t.prereq_religion {
                j.set("prereq_religion", Json::idx(r));
            }
        }
        "CivicType" => {
            let c = &d.civics[CivicType::from_usize(i)];
            j.set("option", Json::opt_idx(c.civic_option_type));
            j.set("anarchy", c.anarchy_length);
            j.set("tech", Json::opt_idx(c.tech_prereq));
            // The only civilization that may run it.
            if let Some(civ) = c.prereq_civilization {
                j.set("civ", Json::idx(civ));
            }
            let imps: Vec<Json> = c
                .improvement_yield_changes
                .iter_enumerated()
                .filter(|(_, y)| y.iter().any(|&v| v != 0))
                .map(|(im, _)| Json::idx(im))
                .collect();
            if !imps.is_empty() {
                j.set("improvements", Json::Arr(imps));
            }
        }
        "ReligionType" => {
            let r = &d.religions[ReligionType::from_usize(i)];
            // The first to discover it founds the religion.
            j.set("tech", Json::opt_idx(r.tech_prereq));
            j.set("alignment", Json::opt_idx(r.alignment));
            if let Some(uc) = r.free_unit_class {
                j.set("free_unit_class", Json::idx(uc));
            }
        }
        "PromotionType" => {
            let own = PromotionType::from_usize(i);
            let p = &d.promotions[own];
            // A link leads only to a promotion some unit can choose, one of a mana sphere, or one the
            // rules give rank by rank (Channeling, Empower, Caravan Guard): the careers replaced the
            // rest of the old tree.
            let linked = |q: PromotionType| {
                d.promotions[q].min_level == -1
                    || !promotion_pick_combats(d, q).is_empty()
                    || d.bonuses.keys().any(|b| ffh_core::ffh::events::adept_mana_promotions(d, b).is_some_and(|ranks| ranks.contains(&q)))
            };
            // Not for one no unit can choose at a level-up (the careers replaced the old tree).
            if let Some(t) = p.tech_prereq.filter(|_| !promotion_pick_combats(d, own).is_empty()) {
                j.set("tech", Json::idx(t));
            }
            let prereqs: Vec<Json> = [p.prereq_promotion, p.prereq_or_promotion1, p.prereq_or_promotion2, p.promotion_prereq_and, p.promotion_prereq_or3, p.promotion_prereq_or4]
                .into_iter()
                .flatten()
                .map(Json::idx)
                .collect();
            if !prereqs.is_empty() && linked(own) {
                j.set("prereqs", Json::Arr(prereqs));
            }
            if let Some(nxt) = p.promotion_next_level.filter(|&q| linked(q)) {
                j.set("next_level", Json::idx(nxt));
            }
        }
        "ProjectType" => {
            let p = &d.projects[ProjectType::from_usize(i)];
            j.set("cost", p.production_cost);
            if let Some(t) = p.tech_prereq {
                j.set("tech", Json::idx(t));
            }
            // Techs any one of which does in place of `tech`.
            if !p.alternative_techs.is_empty() {
                j.set("or_techs", Json::Arr(p.alternative_techs.iter().map(|&t| Json::idx(t)).collect()));
            }
            // The only civilization that may make it.
            if let Some(civ) = p.prereq_civilization {
                j.set("civ", Json::idx(civ));
            }
            if p.world_ritual {
                j.set("world_ritual", true);
            }
            if p.max_global_instances == 1 {
                j.set("max_global", 1);
            } else if p.max_team_instances == 1 {
                j.set("max_team", 1);
            }
        }
        "SpecialistType" => {
            let s = &d.specialists[SpecialistType::from_usize(i)];
            j.set("yields", yields(&s.yield_change));
            j.set("commerces", Json::from(s.commerce_change.to_vec()));
            j.set("great_people", s.great_people_rate_change);
            j.set("experience", s.experience);
        }
        "SpellType" => {
            let s = &d.spells[SpellType::from_usize(i)];
            j.set("global", s.global);
            j.set("causes_war", s.causes_war);
            j.set("range", s.range);
            // A card's world spell, and a spell cast at a distance (docs/CARDS.md).
            j.set("once", s.once);
            // A civilization's world spell: its world ritual brings it.
            if s.ritual_charge.is_some_and(|r| d.projects[r].world_ritual) {
                j.set("world", true);
            }
            // Never cast: given to units on the caster's plot (docs/PORTING.md, "Spells without
            // micromanagement").
            if s.aura {
                j.set("aura", true);
            }
            // The pedia's hidden ones (a second Resurrection, a Freak Show for each race): a
            // promotion's help leaves them out, and so do the inspector's lists.
            if s.base.graphical_only {
                j.set("hidden", true);
            }
            j.set("target", s.target.map(crate::view::cards::target_kind_name));
            if let Some(t) = s.tech_prereq {
                j.set("tech", Json::idx(t));
            }
            // The only civilization whose units cast it.
            if let Some(civ) = s.civilization_prereq {
                j.set("civ", Json::idx(civ));
            }
            let prereq_promos: Vec<Json> = [s.promotion_prereq1, s.promotion_prereq2].into_iter().flatten().map(Json::idx).collect();
            // (A Wonder's outcome is cast without its requirements, and by no promotion's holder.)
            if !prereq_promos.is_empty() && !s.wonder_outcome {
                j.set("prereq_promotions", Json::Arr(prereq_promos));
            }
            if let Some(r) = s.religion_prereq.or(s.state_religion_prereq) {
                j.set("religion", Json::idx(r));
            }
            if let Some(u) = s.create_unit_type {
                j.set("create_unit", Json::idx(u));
            }
            if let Some(b) = s.create_building_type {
                j.set("create_building", Json::idx(b));
            }
            if let Some(p) = s.add_promotion_type1 {
                j.set("add_promotion", Json::idx(p));
            }
        }
        "BuildType" => {
            let b = &d.builds[BuildType::from_usize(i)];
            j.set("improvement", Json::opt_idx(b.improvement));
            j.set("route", Json::opt_idx(b.route));
            j.set("time", b.time);
            j.set("tech", Json::opt_idx(b.tech_prereq));
        }
        "CivilizationType" => {
            // The sea's help (units.js): the water plots more a turn its units in boats move.
            let civ = CivilizationType::from_usize(i);
            let c = &d.civilizations[civ];
            // Its people, plural: what "the ..." takes (state.js civPeople).
            j.set("people", d.civ_people(civ));
            if let Some(race) = c.default_race.filter(|&p| d.promotions[p].race) {
                j.set("default_race", Json::idx(race));
            }
            if c.embarked_moves_change != 0 {
                j.set("embarked_moves_change", c.embarked_moves_change);
            }
            // Its own unit of each class where it is not the class's default unit (`[class, unit]`,
            // the unit -1 when it has none): a type card names a player's own upgrade (the
            // Khazad's Slinger upgrades to the Dwarven Slinger, unit_card.js).
            let own: Vec<Json> = d
                .unit_classes
                .keys()
                .filter(|&k| d.civ_unit(civ, k) != d.unit_classes[k].default_unit_index)
                .map(|k| Json::Arr(vec![Json::idx(k), Json::opt_idx(d.civ_unit(civ, k))]))
                .collect();
            j.set("units", Json::Arr(own));
            // The promotion its fighters start with (the Doviello's), and the battle sheet of each
            // type it can have with it (`[unit, battle]`): the type card shows a player's own.
            if let Some(p) = c.fighter_promotion {
                let sheets: Vec<Json> = d
                    .units
                    .keys()
                    .filter(|&u| d.civ_fighter(civ, u) && !d.units[u].unobtainable)
                    .filter(|&u| d.units[u].unit_class_type.is_none_or(|k| d.civ_unit(civ, k) == Some(u)))
                    .filter_map(|u| Some(Json::Arr(vec![Json::idx(u), crate::view::unit_card::type_battle_with(d, u, Some(p))?])))
                    .collect();
                j.set("fighter_promotion", Json::idx(p));
                j.set("fighters", Json::Arr(sheets));
            }
            // Its own building of each class where it differs from the default (`[class, building]`).
            let own_b: Vec<Json> = d
                .building_classes
                .keys()
                .filter(|&k| d.civ_building(civ, k) != d.building_classes[k].default_building_index)
                .map(|k| Json::Arr(vec![Json::idx(k), Json::opt_idx(d.civ_building(civ, k))]))
                .collect();
            j.set("buildings", Json::Arr(own_b));
        }
        "KeywordType" => {
            // A keyword's reminder text (keywords.jsonc), for a mark drawn on many screens.
            let k = KeywordType::from_usize(i);
            j.set("reminder", crate::view::keywords::reminder(d, k));
            // The keywords whose reminders show with it (itself first, then what it implies).
            j.set("with", Json::Arr(crate::view::keywords::expand(d, [k]).into_iter().map(|w| Json::from(d.keywords[w].base.type_.as_str())).collect()));
        }
        "CommandType" => {
            let c = &d.commands[CommandType::from_usize(i)];
            j.set("confirm", c.confirm_command);
            j.set("all", c.all);
        }
        _ => {}
    }
}

fn build(d: &GameData) -> Json {
    let mut tables = Json::obj();
    for k in KINDS {
        // The action hotkeys and button order (`keys`, `order`) of missions, commands and builds.
        let keys = crate::view::hotkeys::read(d, k.kind);
        let mut list = Vec::with_capacity((k.count)(d));
        for i in 0..(k.count)(d) {
            let name = (k.name)(d, i);
            let mut j = crate::jobj! { "type" => name, "name" => unlinked(&k.display(d, i)) };
            if let Some(base) = (k.base)(d, i) {
                j.set("help", text(d, &base.help));
                j.set("strategy", text(d, &base.strategy));
                j.set("pedia", text(d, &base.civilopedia));
            }
            fields(d, k.kind, i, &mut j);
            // What it does (the help texts, `view::help`); the unique improvements set theirs above.
            if let Some(e) = crate::view::help::effects_of(d, k.kind, i) {
                j.set("effects", e);
            }
            // Its keywords' reminder texts (docs/PLAY_DESIGN.md, "Keywords and reminder text"): by
            // its properties and the marks of its rules text; shown beside that text.
            let texts: Vec<&str> = ["effects", "help", "strategy"].iter().filter_map(|f| j.get(f).and_then(Json::as_str)).collect();
            let kws = crate::view::keywords::of_entry(d, k.kind, i, &texts);
            if !kws.is_empty() {
                j.set("reminders", crate::view::keywords::reminders(d, kws));
            }
            // Under engagement combat: what its combat abilities mean in a battle (the page
            // appends it to `effects` when the game's engagements are on).
            if let Some(n) = crate::view::help::engagement_notes(d, k.kind, i) {
                j.set("effects_engagement", n);
            }
            if let Some((_, a)) = keys.iter().find(|(t, _)| t == name) {
                j.set("keys", Json::Arr(a.bindings.iter().map(crate::view::hotkeys::Binding::to_json).collect()));
                j.set("order", a.order);
            }
            list.push(j);
        }
        tables.set(k.kind, Json::Arr(list));
    }
    crate::jobj! {
        "kinds" => Json::Arr(KINDS.iter().map(|k| Json::from(k.kind)).collect()),
        "tables" => tables,
        "interface_modes" => crate::view::hotkeys::interface_modes_json(),
        "achievements" => crate::view::achievements::data_json(),
        // The global defines the screens use (the sliders' step; the specialist a citizen taken
        // off a plot becomes, -1 for none).
        "defines" => crate::jobj! {
            "commerce_percent_change_increments" => d.defines.commerce_percent_change_increments,
            "default_specialist" => d.defines.default_specialist,
            // The sea (docs/NAVAL.md, section 11): the help's numbers.
            "sea_range" => d.defines.sea_range,
            "sea_attrition_percent" => d.defines.sea_attrition_percent,
            "embarked_moves" => d.defines.embarked_moves,
            "embarked_strength" => d.defines.embarked_strength,
            "sea_wear_free_turns" => d.defines.sea_wear_free_turns,
            "sea_wear_percent" => d.defines.sea_wear_percent,
            "sea_wear_max_percent" => d.defines.sea_wear_max_percent,
            // Named seas (docs/NAVAL.md, section 11, phase 2).
            "sea_hold_percent" => d.defines.sea_hold_percent,
            "port_siege_heal_percent" => d.defines.port_siege_heal_percent,
            "shore_fire_ships" => d.defines.shore_fire_ships,
            "intercept_min_odds" => d.defines.intercept_min_odds,
            // Outposts (docs/NAVAL.md, section 9).
            "outpost_max_pop" => d.defines.outpost_max_pop,
            "outpost_raise_cost" => d.defines.outpost_raise_cost,
            "lane_raid_gold" => d.defines.lane_raid_gold,
            "lane_raid_gold_contested" => d.defines.lane_raid_gold_contested,
            "lane_starve_turns" => d.defines.lane_starve_turns,
            // Crusades' help (crusade.js): the unhappiness of defying a council, in turns at
            // normal speed.
            "defy_resolution_anger_divisor" => d.defines.defy_resolution_anger_divisor,
            // The unit card (`view::unit_card`): a battle's rounds, a crit's damage, and the
            // reference defences of each row's `dmg` (the stat sheet's scale).
            "engagement_rounds" => d.defines.engagement_rounds,
            // An assault's battles against one city a turn (docs/ENGAGEMENTS.md).
            "engagement_assault_battles" => d.defines.engagement_assault_battles,
            "engagement_crit_damage_percent" => d.defines.engagement_crit_damage_percent,
            "card_ref_defenses" => Json::Arr(crate::view::unit_card::CARD_REF_DEFENSES.iter().map(|&r| Json::from(r)).collect()),
        },
    }
}

/// The `data` reply (built once per process; the data is global).
pub fn data(d: &'static GameData) -> &'static Json {
    static DATA: OnceLock<Json> = OnceLock::new();
    DATA.get_or_init(|| build(d))
}

#[cfg(test)]
mod tests {
    use super::unlinked;
    use ffh_data::*;

    /// The Causeway is marked for the tile panel's Defense row (`plot_tip.js tileDefense`; the
    /// audit's F1852).
    #[test]
    fn a_causeway_is_a_land_bridge() {
        let d = ffh_data::global();
        let rows = super::data(d);
        let rows = rows.get("tables").unwrap().get("ImprovementType").unwrap().as_arr().unwrap();
        for (name, bridge) in [("IMPROVEMENT_CAUSEWAY", true), ("IMPROVEMENT_PIRATE_COVE", false)] {
            assert_eq!(rows[d.t::<ImprovementType>(name).idx()].get("land_bridge").is_some(), bridge, "{name}");
        }
    }

    /// The tech inspector's labels (the entity audit, F1850 and F1849): a world ritual and the world
    /// spell it brings say so, a once-per-game ritual and a card's spell do not; and a building's
    /// row holds every resource it provides, apart from those it needs.
    #[test]
    fn rows_say_what_is_a_world_ritual_and_what_a_building_provides() {
        let d = ffh_data::global();
        let data = super::data(d);
        let row = |kind: &str, i: usize| &data.get("tables").unwrap().get(kind).unwrap().as_arr().unwrap()[i];
        let project = |name: &str| row("ProjectType", d.t::<ProjectType>(name).idx());
        assert!(project("PROJECT_RITUAL_SANCTUARY").get("world_ritual").is_some() && project("PROJECT_RITUAL_SANCTUARY").get("max_global").is_none());
        assert!(project("PROJECT_GENESIS").get("world_ritual").is_none() && project("PROJECT_GENESIS").get("max_global").is_some());
        for s in d.spells.keys() {
            assert_eq!(row("SpellType", s.idx()).get("world").is_some(), d.projects.keys().any(|p| d.projects[p].world_ritual && d.spells[s].ritual_charge == Some(p)), "{}", d.type_name(s));
            assert!(!(d.spells[s].once && row("SpellType", s.idx()).get("world").is_some()), "{}", d.type_name(s));
        }
        assert!(row("SpellType", d.t::<SpellType>("SPELL_SANCTUARY").idx()).get("world").is_some());
        let bonuses = |building: &str, key: &str| -> Vec<i64> {
            row("BuildingType", d.t::<BuildingType>(building).idx()).get(key).and_then(|v| v.as_arr()).map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_default()
        };
        let ids = |names: &[&str]| -> Vec<i64> { names.iter().map(|n| d.t::<BonusType>(n).idx() as i64).collect() };
        assert_eq!(bonuses("BUILDING_PALACE_HIPPUS", "free_bonuses"), ids(&["BONUS_HORSE", "BONUS_MANA_NATURE", "BONUS_MANA_AIR"]));
        assert_eq!(bonuses("BUILDING_BREWERY", "free_bonuses"), ids(&["BONUS_ALE"]));
        assert!(bonuses("BUILDING_BREWERY", "prereq_bonuses").is_empty());
        assert_eq!(bonuses("BUILDING_TOWER_OF_NECROMANCY", "prereq_bonuses"), ids(&["BONUS_MANA_CHAOS", "BONUS_MANA_DEATH", "BONUS_MANA_ENTROPY", "BONUS_MANA_SHADOW"]));
    }

    /// The tech inspector's chips: a row says whose it is, and only a promotion some unit can
    /// choose names its tech.
    #[test]
    fn rows_behind_a_tech_say_who_can_use_them() {
        let d = ffh_data::global();
        let row = |kind: &str, i: usize| &super::data(d).get("tables").unwrap().get(kind).unwrap().as_arr().unwrap()[i];
        let int = |kind: &str, i: usize, field: &str| row(kind, i).get(field).and_then(|v| v.as_i64());
        let civ = |name: &str| Some(d.t::<CivilizationType>(name).idx() as i64);
        assert_eq!(int("SpellType", d.t::<SpellType>("SPELL_UPGRADE_ARCHER").idx(), "civ"), civ("CIVILIZATION_BARBARIAN"));
        assert_eq!(int("CivicType", d.t::<CivicType>("CIVIC_CRUSADE").idx(), "civ"), civ("CIVILIZATION_BANNOR"));
        for p in d.projects.keys() {
            assert_eq!(int("ProjectType", p.idx(), "civ"), d.projects[p].prereq_civilization.map(|c| c.idx() as i64), "{}", d.type_name(p));
            let others = row("ProjectType", p.idx()).get("or_techs").and_then(|v| v.as_arr()).map_or(0, |a| a.len());
            assert_eq!(others, d.projects[p].alternative_techs.len(), "{}", d.type_name(p));
        }
        for (name, listed) in [("PROMOTION_CITY_RAIDER1", false), ("PROMOTION_SUBDUE_ANIMAL", false), ("PROMOTION_MOBILITY1", true), ("PROMOTION_SPELLBREAKER", true)] {
            assert_eq!(int("PromotionType", d.t::<PromotionType>(name).idx(), "tech").is_some(), listed, "{name}");
        }
        // Nor do the links between promotions lead to one no unit can choose or be given (the audit's
        // F1222 and F1225).
        for (name, prereqs) in [
            ("PROMOTION_SUBDUE_BEASTS", false),
            ("PROMOTION_SUBDUE_ANIMAL", false),
            ("PROMOTION_ACCURACY", false),
            ("PROMOTION_MOBILITY2", false),
            ("PROMOTION_MEDIC2", false),
            ("PROMOTION_SENTRY2", false),
            ("PROMOTION_MARCH", false),
            ("PROMOTION_COMMAND4", false),
            ("PROMOTION_FIRE2", true),
            ("PROMOTION_NAVIGATION2", true),
            ("PROMOTION_COMBAT2", true),
            ("PROMOTION_CARAVAN_GUARD_3", true),
        ] {
            assert_eq!(row("PromotionType", d.t::<PromotionType>(name).idx()).get("prereqs").is_some(), prereqs, "{name}");
        }
        for (name, next) in [
            ("PROMOTION_MEDIC1", false),
            ("PROMOTION_COMMAND3", false),
            ("PROMOTION_MOBILITY1", false),
            ("PROMOTION_FIRE1", true),
            ("PROMOTION_CHANNELING1", true),
            ("PROMOTION_EMPOWER1", true),
            ("PROMOTION_COMBAT1", true),
        ] {
            assert_eq!(int("PromotionType", d.t::<PromotionType>(name).idx(), "next_level").is_some(), next, "{name}");
        }
        // A unit nothing gives is marked; one the rules create is not, whatever its cost (F1222).
        for (name, hidden) in [("UNIT_GAELAN", true), ("UNIT_MARY", true), ("UNIT_MUIRIN", true), ("UNIT_ROSIER_OATHTAKER", true), ("UNIT_GURID", true), ("UNIT_MARGALARD", true), ("UNIT_SAILORS_DIRGE", true), ("UNIT_AURIC", true), ("UNIT_LEVIATHAN", false), ("UNIT_AZER", false), ("UNIT_MAGE", false)] {
            assert_eq!(row("UnitType", d.t::<UnitType>(name).idx()).get("hidden").is_some(), hidden, "{name}");
        }
        // No promotion opens a spell that only Wonder casts (F1226); an aura keeps its promotion.
        for s in d.spells.keys().filter(|&s| d.spells[s].wonder_outcome) {
            assert!(row("SpellType", s.idx()).get("prereq_promotions").is_none(), "{}", d.type_name(s));
        }
        for (name, hidden) in [("SPELL_RESSURECTION", false), ("SPELL_RESSURECTION_GRAVEYARD", true)] {
            assert_eq!(row("SpellType", d.t::<SpellType>(name).idx()).get("hidden").is_some(), hidden, "{name}");
        }
        for (name, aura) in [("SPELL_HASTE", true), ("SPELL_BLAZE", false)] {
            let r = row("SpellType", d.t::<SpellType>(name).idx());
            assert!(r.get("prereq_promotions").is_some() && r.get("aura").is_some() == aura, "{name}");
        }
        for (name, listed) in [("SPELL_STONESKIN", false), ("SPELL_RUST", false), ("SPELL_FIREBALL", true)] {
            assert_eq!(row("SpellType", d.t::<SpellType>(name).idx()).get("prereq_promotions").is_some(), listed, "{name}");
        }
    }

    /// An improvement whose healing, defense around it, sight, happiness, standing as a city, or
    /// effect in battles no other field tells sends its generated effects.
    #[test]
    fn improvements_send_the_effects_nothing_else_tells() {
        let d = ffh_data::global();
        let rows = super::data(d).get("tables").unwrap().get("ImprovementType").unwrap().as_arr().unwrap();
        let told: [(&str, &[&str]); 14] = [
            ("IMPROVEMENT_FORT", &["+5% defense to its owner's cities and ships within"]),
            ("IMPROVEMENT_CASTLE", &["+10% heal rate", "+10% defense to its owner's cities and ships within 2 tiles"]),
            ("IMPROVEMENT_CITADEL", &["+20% heal rate", "+15% defense to its owner's cities and ships within 3 tiles", "+1 to unit visibility range"]),
            ("IMPROVEMENT_TOWER", &["+2 to unit visibility range"]),
            ("IMPROVEMENT_PENGUINS", &["+1[ICON_HAPPY] in nearby cities"]),
            ("IMPROVEMENT_PIRATE_COVE", &["Acts as a city for combat purposes"]),
            ("IMPROVEMENT_PIRATE_HARBOR", &["Acts as a city for combat purposes", "+10% heal rate"]),
            ("IMPROVEMENT_PIRATE_PORT", &["Acts as a city for combat purposes", "+20% heal rate"]),
            ("IMPROVEMENT_CAIRN", &["In battles on this tile: +7.5 DEF for the defender's units", "+2 to unit visibility range"]),
            ("IMPROVEMENT_TRENCH", &["In battles on this tile: the attacker's hits", "deal 80%"]),
            ("IMPROVEMENT_TRADING_POST", &["Built only outside all borders", "its builder's territory", "or more from every city"]),
            ("IMPROVEMENT_ENCLAVE", &["Requires the Kuriotate"]),
            ("IMPROVEMENT_LUMBERMILL", &["+1[ICON_PRODUCTION]", "+1[ICON_COMMERCE] next to a river"]),
            ("IMPROVEMENT_FARM", &["+1[ICON_FOOD] if irrigated"]),
        ];
        for (name, parts) in told {
            let effects = rows[d.t::<ImprovementType>(name).idx()].get("effects").and_then(|e| e.as_str()).unwrap_or("");
            for part in parts {
                assert!(effects.contains(part), "{name}: {part}: {effects}");
            }
        }
        // The unlock card's (tech_inspector.js), sent only where there are any.
        let sent = |name: &str, key: &str| rows[d.t::<ImprovementType>(name).idx()].get(key).cloned();
        assert_eq!(sent("IMPROVEMENT_LUMBERMILL", "river_yields"), Some(crate::json::Json::from(vec![0i32, 0, 1])));
        assert_eq!(sent("IMPROVEMENT_FARM", "irrigated_yields"), Some(crate::json::Json::from(vec![1i32, 0, 0])));
        assert!(sent("IMPROVEMENT_FARM", "river_yields").is_none() && sent("IMPROVEMENT_MINE", "irrigated_yields").is_none());
    }

    #[test]
    fn every_playable_tech_has_its_own_attributed_verse() {
        let d = ffh_data::global();
        let rows = super::data(d).get("tables").unwrap().get("TechType").unwrap().as_arr().unwrap();
        let mut seen = std::collections::HashSet::new();
        for (tech, row) in d.techs.iter().zip(rows) {
            let quote = row.get("quote").and_then(|q| q.as_str());
            if tech.disable || tech.card.is_some() {
                assert!(quote.is_none());
                continue;
            }
            let (verse, credit) = quote.and_then(|q| q.split_once("\n\n— ")).unwrap_or_else(|| panic!("missing verse or credit for {}", tech.base.type_));
            assert!(!verse.trim().is_empty() && credit.contains(", ") && seen.insert(verse), "{}", tech.base.type_);
        }
    }

    #[test]
    fn names_lose_their_links() {
        assert_eq!(unlinked("Build a [LINK=IMPROVEMENT_FARM]Farm[\\LINK]"), "Build a Farm");
        assert_eq!(unlinked("+1 Trade Route ([ICON_TRADE])"), "+1 Trade Route ([ICON_TRADE])");
        assert_eq!(unlinked("Warrior"), "Warrior");
        assert_eq!(unlinked("a [b"), "a [b");
    }
}
