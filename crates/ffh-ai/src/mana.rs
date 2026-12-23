//! Mana as an economy. Map generation fixes each resource's sphere, and no unit builds a node
//! (the owner's decision, 2026-11-29): a sphere's resource on a plot we own counts for us once our
//! team knows the sphere's technology (`BonusInfo::tech_free`, the owner's decision; no route
//! needed, the default), or at once where a node (the Amurites' Wellspring) or a unique site
//! stands on it (the default; `Game::plot_land_mana`, `ffh_core::mana`). A plot with mana takes no
//! other improvement.
//!
//! What a node of a type is worth ([`node_value`]), on `production::building_value`'s scale for
//! the whole empire:
//! - the bonus's own effects in every city, read from the bonus data (`CvCity::processBonus`):
//!   Mind +3% research, Law -5% maintenance, Spirit +5% great people, Enchantment +1 happiness,
//!   Life +1 health (each node again where the bonus is `bModifierPerBonus`), Body and Entropy
//!   healing, Earth resource discovery, Chaos mutation;
//! - the first node of a type opens its sphere to our casters: the spells the sphere's promotions
//!   open, for the casters we have and one we could train ([`magic::sphere_value`]);
//! - units with an affinity for the mana grow stronger with every node;
//! - the first node of a type opens the buildings that need the mana (the Luchuirp's Blasting
//!   Workshop needs Fire, Pallens Engine Sun, the Adularia Chamber Shadow): each worth what
//!   `production::building_value` gives it in our best city for it ([`buildings_value`]).
//!
//! Nothing is built for mana. Research values a sphere's technology by the deposits of its
//! spheres we own whose mana does not count yet ([`tech_value`], More Naval AI's `AI_techValue`
//! mana term); the Wellspring (`civs::amurites`) and Agares's Well (`cards_economy`) choose their
//! mana by [`node_value`].

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// A typed mana bonus (`BONUSCLASS_MANA`).
pub fn is_mana(d: &GameData, b: BonusType) -> bool {
    d.bonuses[b].bonus_class_type.map_or(-1, |c| c.i()) == d.defines.bonusclass_mana
}

/// Is mana `b` outlawed for `p`: a resolution of the Overcouncil bans it and `p` is a full member? It
/// then counts nothing, however many `p` owns (`Game::player_get_num_available_bonuses`,
/// `Game::city_num_bonuses`), and reads as one `p` lacks.
pub fn outlawed(g: &Game, p: PlayerId, b: BonusType) -> bool {
    g.no_bonus[b] && g.player_is_full_member(p, VoteSourceType(0))
}

/// One more node of type `bonus` for player `p`, on `production::building_value`'s scale summed
/// over our cities (see the module doc); nothing while it is [`outlawed`].
pub fn node_value(g: &Game, p: PlayerId, bonus: BonusType) -> i32 {
    if outlawed(g, p, bonus) {
        return 0;
    }
    let have = g.player_has_bonus(p, bonus);
    let mut v = copy_value(g, p, bonus, have);
    if !have {
        v += buildings_value(g, p, bonus);
    }
    crate::ext::node_value(g, p, bonus, v) // trait-play
}

/// [`node_value`] before the traits' term, as if we had (`have`) or lacked a node of `bonus`.
fn copy_value(g: &Game, p: PlayerId, bonus: BonusType, have: bool) -> i32 {
    if outlawed(g, p, bonus) {
        return 0;
    }
    let d = g.d;
    let info = &d.bonuses[bonus];
    let pl = &g.players[p];
    let mut v = 0;
    // The bonus's effects: in full for the first node, again for each further one where the
    // modifiers count every copy.
    if !have || info.modifier_per_bonus {
        let gold_value = if info.maintenance_modifier != 0 { crate::valuation::gold_points(g, p) } else { 0 };
        for &c in &pl.cities {
            let research = g.city_commerce_rate(c, CommerceType::COMMERCE_RESEARCH).max(0);
            v += info.research_modifier * research * crate::valuation::BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_RESEARCH.idx()] / 10;
            v += -info.maintenance_modifier * g.cities[c].maintenance.max(0) / 100 * gold_value / 100;
            v += info.great_people_rate_modifier * g.cities[c].population / 4;
            v += crate::valuation::happiness_points(g, c, info.happiness);
            v += crate::valuation::health_points(g, c, info.health);
        }
        let n = pl.cities.len() as i32;
        v += info.heal_change * 2 * n;
        v += -info.heal_change_enemy * n * if at_civ_war(g, p) { 4 } else { 1 };
        v += info.discover_rand_modifier;
        v += info.mutate_chance * 5;
    }
    // The first node opens the sphere to our casters (and the buildings that need the mana:
    // `node_value`).
    if !have {
        v += SPELL_SCALE * spells_value(g, p, bonus);
    }
    // Affinities (a unit's attack and defence grow with the mana of its type: Fire Elementals,
    // ...; ten points a resource).
    let affinity: i32 = pl.units.iter().map(|&u| g.units[u].bonus_affinity[bonus].max(0)).sum();
    v += affinity * 4;
    v
}

/// `n` of `bonus` from a building (`<FreeBonus>`: the Soul Forge's Death mana, the Brewing House's
/// Ale, the Mines of Gal-Dur's iron), on the same scale: its effects and spells as a node's, but not
/// the buildings that need it, whose value may be this very building's. A first resource with no
/// happiness or health (metal, horses) is worth what units and buildings make of it, by the rules'
/// own estimate (`player_ai_bonus_val`), at half and at most 200.
pub fn free_bonus_value(g: &Game, p: PlayerId, bonus: BonusType, n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let info = &g.d.bonuses[bonus];
    let have = g.player_has_bonus(p, bonus);
    let mut v = copy_value(g, p, bonus, have).max(0);
    if n > 1 && info.modifier_per_bonus {
        v += (n - 1) * copy_value(g, p, bonus, true).max(0);
    }
    if !have && !is_mana(g.d, bonus) && info.happiness == 0 && info.health == 0 {
        v += g.player_ai_bonus_val(p, bonus, 1).clamp(0, 400) / 2;
    }
    v
}

/// The buildings our cities build (each its civilization's) that need mana `bonus` (`<Bonus>` or
/// one of `<PrereqBonuses>`) and whose tech we know, but for a wonder nobody or none of our cities can
/// build again and one whose number of mana types we have without it: each worth its value in the
/// city of ours where it is worth most and
/// not yet built (`production::building_value`, effects in the rules' code included).
fn buildings_value(g: &Game, p: PlayerId, bonus: BonusType) -> i32 {
    let d = g.d;
    let team = g.players[p].team;
    let mut v = 0;
    for b in d.buildings.keys() {
        let info = &d.buildings[b];
        let needs = info.prereq_and_bonus == Some(bonus) || info.prereq_or_bonuses.contains(&Some(bonus));
        let Some(class) = info.building_class_type else { continue };
        if !needs || !info.prereq_and_tech.map_or(true, |t| g.team_is_has_tech(team, Some(t))) {
            continue;
        }
        if g.is_building_class_maxed_out(class, 0) || g.team_is_building_class_maxed_out(team, class, 0) || g.player_is_building_class_maxed_out(p, class, 0) {
            continue;
        }
        // (A tower needs two or three of its four types, whichever they are.)
        let have = info.prereq_or_bonuses.iter().flatten().filter(|&&b| b != bonus && g.player_has_bonus(p, b)).count() as i32;
        if info.prereq_and_bonus != Some(bonus) && have >= info.prereq_or_bonuses_needed {
            continue;
        }
        let best = g.players[p].cities.iter().filter(|&&c| d.civ_building(g.city_civilization_type(c), class) == Some(b) && g.city_num_building(c, b) == 0).map(|&c| crate::production::building_value(g, c, b, 0)).max().unwrap_or(0);
        v += best.max(0);
    }
    v
}

/// At war with another civilization.
pub(crate) fn at_civ_war(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    let barb = g.barbarian_team();
    g.teams.keys().any(|t| t != team && t != barb && g.teams[t].alive_count > 0 && g.at_war(team, t))
}

/// `spell_worth`-scale points (Combat I about 40) to `building_value` points.
const SPELL_SCALE: i32 = 3;

/// The spells the sphere of `bonus` opens for our casters, on `magic::promotion_value`'s scale:
/// half its first promotion's worth to each caster of ours that lacks it (it may have no pick
/// left), and in full to one more caster, when we could train one.
fn spells_value(g: &Game, p: PlayerId, bonus: BonusType) -> i32 {
    let d = g.d;
    // The sphere's first promotion is the one that needs the mana (Fire I; Fire II needs Fire I).
    let Some(sphere) = d.promotions.keys().find(|&pr| d.promotions[pr].bonus_prereq == Some(bonus)) else {
        return 0;
    };
    let mut v = 0;
    for &u in &g.players[p].units {
        if is_caster(g, u) && !g.units[u].has_promotion[sphere] {
            v += crate::magic::promotion_value(g, u, sphere) / 2;
        }
    }
    if can_train_caster(g, p) {
        v += crate::magic::sphere_value(g, p, sphere);
    }
    v
}

/// A spellcaster of ours by trade (an adept or better, not a hero): what the caster roles use.
pub fn is_caster(g: &Game, u: UnitId) -> bool {
    matches!(
        g.units[u].ai_type,
        Some(UnitAIType::UNITAI_MAGE) | Some(UnitAIType::UNITAI_WARWIZARD) | Some(UnitAIType::UNITAI_MANA_UPGRADE) | Some(UnitAIType::UNITAI_TERRAFORMER)
    ) && is_arcane(g.d, g.units[u].unit_type)
}

/// An arcane unit type of the caster corps: of the Adept unit combat, not the barbarians' own (the
/// Disciple of Acheron, the Son of the Inferno) nor a card unit another module trains and plays
/// (the Homunculus, the Host Illusionist: `cards_battle_magic`). The apprentices and the heroes
/// among them that default to the attack or hero AI take no caster role ([`is_caster`] reads the
/// unit's AI type).
pub fn is_arcane(d: &GameData, t: UnitType) -> bool {
    static ADEPT: std::sync::OnceLock<Option<UnitCombatType>> = std::sync::OnceLock::new();
    let adept = *ADEPT.get_or_init(|| d.ty::<UnitCombatType>("UNITCOMBAT_ADEPT"));
    let info = &d.units[t];
    adept.is_some()
        && info.unit_combat_type == adept
        && !info.prereq_civ.is_some_and(|c| c.i() == d.defines.barbarian_civilization)
        && !crate::ext::own_unit(d, t)
}

/// Could we train a caster (an arcane unit with the mage's default AI; its techs, the Mage Guild
/// it may need aside)?
fn can_train_caster(g: &Game, p: PlayerId) -> bool {
    let d = g.d;
    d.units.keys().any(|t| {
        let info = &d.units[t];
        is_arcane(d, t) && info.production_cost > 0 && info.min_level == 0 && info.default_unit_ai_type == Some(UnitAIType::UNITAI_MAGE) && g.player_offers_unit(p, t) && g.player_can_train(p, t, false, false, false)
    })
}

/// Plots of ours, anywhere in our borders, with a sphere's resource (revealed to our team) whose
/// mana does not count for us yet (`Game::plot_land_mana`): it will once we know the sphere's
/// technology. In plot order, with the sphere.
pub fn waiting_deposits(g: &Game, p: PlayerId) -> Vec<(PlotIdx, BonusType)> {
    let d = g.d;
    let team = g.players[p].team;
    g.map
        .plot_ids()
        .filter(|&q| g.map.plots[q].owner == Some(p))
        .filter_map(|q| g.plot_get_non_obsolete_bonus_type(q, team).filter(|&b| d.bonuses[b].tech_free.is_some()).map(|b| (q, b)))
        .filter(|&(q, _)| g.plot_land_mana(q).is_none())
        .collect()
}

/// What tech `t` is worth for mana: the spheres it makes count (`tech_free == t`) on the plots of
/// ours that wait for it ([`waiting_deposits`]), each sphere's first deposit at [`node_value`],
/// further ones as further nodes; half of the sum, the scale research has read since nodes were
/// built.
pub fn tech_value(g: &Game, p: PlayerId, t: TechType) -> i32 {
    let d = g.d;
    let team = g.players[p].team;
    if g.team_is_has_tech(team, Some(t)) || !d.bonuses.iter().any(|b| b.tech_free == Some(t)) {
        return 0;
    }
    let mut seen: Vec<BonusType> = Vec::new();
    let mut value = 0;
    for (_, b) in waiting_deposits(g, p) {
        if d.bonuses[b].tech_free != Some(t) {
            continue;
        }
        value += if seen.contains(&b) { copy_value(g, p, b, true) } else { node_value(g, p, b) };
        seen.push(b);
    }
    value / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mana a resolution bans is worth nothing to a full member of the Overcouncil, as a node,
    /// a waiting deposit's technology, or in a trade, nor to a Summoner; out of favour it is again.
    #[test]
    fn outlawed_mana_is_worth_nothing() {
        let mut g = crate::testkit::one_landmass_game_with(37, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let (us, them) = (PlayerId(0), PlayerId(1));
        g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(them, 14, 5, true, true);
        let vs = VoteSourceType(0);
        let civic = d.vote_sources[vs].civic.expect("the council's civic");
        g.player_set_civics(us, d.civics[civic].civic_option_type.expect("its option"), Some(civic));
        assert!(g.player_is_full_member(us, vs));
        let death = d.t::<BonusType>("BONUS_MANA_DEATH");
        let tech = d.bonuses[death].tech_free.expect("its technology");
        // Two deposits that wait for it: the second is priced as a further node.
        for y in [4, 5] {
            let q = g.map.plot_xy(5, y).unwrap();
            assert_eq!(g.map.plots[q].owner, Some(us));
            g.plot_set_bonus_type(q, Some(death));
        }
        let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 4, 5, None, None);
        g.unit_change_bonus_affinity(u, death, 100);
        g.player_set_has_trait(us, d.t::<TraitType>("TRAIT_SUMMONER"), true);
        assert_eq!(waiting_deposits(&g, us).len(), 2);
        // (In a deal Law, which no leader dislikes.)
        let law = d.t::<BonusType>("BONUS_MANA_LAW");
        let worth = |g: &Game| [node_value(g, us, death), copy_value(g, us, death, true), tech_value(g, us, tech), crate::trade::bonus_trade_val(g, us, law, them, 1)];
        let open = worth(&g);
        assert!(open.iter().all(|&v| v > 0), "{open:?}");
        g.no_bonus[death] = true;
        g.no_bonus[law] = true;
        assert_eq!(worth(&g), [0; 4]);
        g.player_set_loyal_member(us, vs, false);
        assert!(worth(&g).iter().all(|&v| v > 0), "no member: the ban does not bind us");
    }

    /// Mana opens no wonder that is used up: not a second tower for our other cities, not a world
    /// wonder built elsewhere, nor a tower whose number of mana types we have already.
    #[test]
    fn mana_opens_no_wonder_that_is_used_up() {
        let mut g = crate::testkit::one_landmass_game_with(39, &["CIVILIZATION_HIPPUS", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let us = PlayerId(0);
        let first = g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(us, 9, 5, true, true);
        g.team_set_has_tech(g.players[us].team, d.t::<TechType>("TECH_DIVINATION"), true, Some(us), false, false);
        let (tower, shrine) = (d.t::<BuildingType>("BUILDING_TOWER_OF_DIVINATION"), d.t::<BuildingType>("BUILDING_SHRINE_OF_SIRONA"));
        let [law, sun, spirit, mind] = ["LAW", "SUN", "SPIRIT", "MIND"].map(|n| d.t::<BonusType>(&format!("BONUS_MANA_{n}")));
        assert!([law, sun, spirit, mind].iter().all(|&b| !g.player_has_bonus(us, b)), "the fixture: none of the tower's mana");
        // (Mind opens the tower alone, Spirit the Shrine of Sirona too.)
        assert!(buildings_value(&g, us, mind) > 0);
        for b in [law, sun, spirit] {
            assert!(buildings_value(&g, us, mind) > 0, "two of the three types at most");
            g.city_change_free_bonus(first, b, 1);
            assert!(g.player_has_bonus(us, b));
        }
        assert_eq!(buildings_value(&g, us, mind), 0, "the tower has its three types");
        g.city_change_free_bonus(first, spirit, -1);
        let both = buildings_value(&g, us, spirit);
        g.city_set_num_real_building(first, tower, 1);
        assert_eq!(buildings_value(&g, us, mind), 0, "the tower stands");
        let alone = buildings_value(&g, us, spirit);
        assert!(0 < alone && alone < both, "{alone} of {both}");
        g.building_class_created_count[d.buildings[shrine].building_class_type.expect("its class")] = 1;
        assert_eq!(buildings_value(&g, us, spirit), 0, "another civilization has the shrine");
    }

    #[test]
    fn typed_mana() {
        let d = ffh_data::global();
        let fire = d.t::<BonusType>("BONUS_MANA_FIRE");
        assert!(is_mana(d, fire));
        assert!(!is_mana(d, d.t::<BonusType>("BONUS_MANA")), "raw mana is its own class");
    }

    /// The arcane units: the 14 types that built mana nodes until no unit did (2026-11-29), and
    /// the Adept-combat units that never did, whose default AI keeps them out of the caster roles.
    #[test]
    fn arcane_units() {
        let d = ffh_data::global();
        let mut arcane: Vec<&str> = d.units.keys().filter(|&t| is_arcane(d, t)).map(|t| d.units[t].base.type_.as_str()).collect();
        arcane.sort_unstable();
        let builders = [
            "UNIT_ADEPT", "UNIT_ARCHMAGE", "UNIT_ARCHON", "UNIT_EATER_OF_DREAMS", "UNIT_GAELAN", "UNIT_GOVANNON", "UNIT_HEMAH", "UNIT_ILLUSIONIST", "UNIT_IMP", "UNIT_LICH",
            "UNIT_MAGE", "UNIT_MOBIUS_WITCH", "UNIT_SHAMAN", "UNIT_WIZARD",
        ];
        let others = ["UNIT_APPRENTICE", "UNIT_CORLINDALE", "UNIT_GIBBON", "UNIT_LICH_PRINCE", "UNIT_MOKKA"];
        let mut want: Vec<&str> = builders.iter().chain(&others).copied().collect();
        want.sort_unstable();
        assert_eq!(arcane, want);
        for n in others {
            let ai = d.units[d.t::<UnitType>(n)].default_unit_ai_type;
            assert!(matches!(ai, Some(UnitAIType::UNITAI_ATTACK) | Some(UnitAIType::UNITAI_HERO)), "{n}: {ai:?}");
        }
        assert!(!is_arcane(d, d.t::<UnitType>("UNIT_WORKER")));
        assert!(!is_arcane(d, d.t::<UnitType>("UNIT_DISCIPLE_OF_ACHERON")));
        assert!(!is_arcane(d, d.t::<UnitType>("UNIT_HOMUNCULUS")));
    }
}
