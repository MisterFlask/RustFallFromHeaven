//! A city's perk (docs/SPECIALTIES.md): which of its three offers an AI city takes. The choice
//! is permanent, so an offer is valued by the city as it is and by what it is likely to go on doing,
//! in building points (`production::building_value`'s scale: a hammer a turn is 150).

use ffh_core::city::specialties::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::production as prod;
use crate::valuation as val;

/// What a perk that only helps now and then is worth: units healing or moving faster in a city no rival is
/// near, a rush with gold without the civic.
const NOW_AND_THEN: i32 = 60;

/// What perk `s` is worth to city `c`, for the units of `class` or with the resource `mana` it rolled.
pub fn value(g: &Game, c: CityId, s: u8, class: Option<UnitCombatType>, mana: Option<BonusType>) -> i32 {
    let d = g.d;
    let city = &g.cities[c];
    let p = city.owner;
    let hammers = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(0);
    let hammer = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] * 10;
    let commerce = |k: CommerceType| val::BUILDING_COMMERCE_WEIGHTS[k.idx()] * 10;
    let culture = |x100: i32| crate::valuation::civic_culture(g, c, x100) * val::CIVIC_POINT;
    let food = |n: i32| crate::empire::civic_food_value(g, c, n, false) * val::CIVIC_POINT;
    // As a building's experience (`building_value`): each point by the hammers, for the share of the
    // city's units it reaches.
    let experience = |n: i32, share: i32| n * hammers.min(15) * 4 * share / 100;
    let front = crate::defense::rival_defenders(g, c) > 0;
    match s {
        FOOD => food(PERK_FOOD),
        // The food it would take to grow the second citizen, while there is room for one
        // (`Game::city_population_growth`'s test).
        DOUBLE_GROWTH if g.city_unhappy_level(c, 2) <= g.city_happy_level(c) => food(g.city_food_difference(c, true).max(0)),
        // Half again on the wonders, in the cities that build them (`production::top_production_city`),
        // for about a third of their turns.
        WONDERS if prod::top_production_city(g, c, |_| true) => hammers * hammer / 6,
        GREAT_PEOPLE => (g.city_great_people_rate(c) + city.population / 4) * val::GREAT_PERSON_POINT,
        SAGES => {
            let specialists = d.specialists.keys().map(|k| city.specialist_count[k] + city.free_specialist_count[k]).sum::<i32>();
            // (Any number of Sages: a few more citizens will work as one.)
            (specialists + city.population / 4) * PERK_SPECIALIST_RESEARCH * commerce(CommerceType::COMMERCE_RESEARCH)
        }
        CULTURE => culture(g.city_commerce_rate_times100(c, CommerceType::COMMERCE_CULTURE) / 2),
        RELIGIONS => {
            let n = d.religions.keys().filter(|&r| city.has_religion[r]).count() as i32;
            culture(100 * PERK_RELIGION_CULTURE * n) + n * PERK_RELIGION_GOLD * commerce(CommerceType::COMMERCE_GOLD)
        }
        // A size more for each city it founds, while there is land to found them on.
        SETTLERS if !crate::naval::home_is_full(g, p) => 2 * NOW_AND_THEN,
        CLASS_XP => experience(PERK_CLASS_XP, class.map_or(0, |k| crate::code_effects::combat_share(g, c, k))),
        // (The movement as much as the experience.)
        NAVAL => experience(2 * PERK_NAVAL_XP, crate::code_effects::naval_share(g, c)),
        MANA => mana.map_or(0, |b| crate::mana::free_bonus_value(g, p, b, 1)),
        HEALING if front => 3 * NOW_AND_THEN,
        HEALING | MOVEMENT | GOLD_RUSH => NOW_AND_THEN,
        // Its production from each citizen the city's food grows: about every other one is spent under
        // Slavery. An empire that has not adopted it may never: a third of that.
        POP_RUSH => {
            let surplus = g.city_food_difference(c, true).max(0);
            let rushes = d.hurries.keys().any(|h| d.hurries[h].production_per_population > 0 && g.player_can_hurry(p, h));
            let each = g.city_extra_production_difference(c, g.at_hurry_speed(PERK_RUSH_PRODUCTION));
            each * hammer * surplus / g.city_growth_threshold(c).max(1) / if rushes { 2 } else { 6 }
        }
        // The unit's hammers less the food its citizens grew on, for the third of the time the AI
        // drafts (`draft::turn`: in peril, at war, or citizens idle).
        DRAFT => g.city_conscript_unit(c).map_or(0, |u| {
            // (Priced a turn's food at a time: `food` is of an income, not of a store.)
            let eaten = g.city_conscript_population(c) * g.city_growth_threshold(c);
            let gain = g.city_production_needed_unit(c, u) * hammer - eaten * food(1);
            (gain / g.specialty_draft_turns() / 3).max(0)
        }),
        _ => 0,
    }
}

/// The offer city `c` takes: the one worth most, of equals the first.
pub fn choose(g: &Game, c: CityId) -> Option<usize> {
    let p = g.cities[c].owner;
    let worth: Vec<(i32, u8)> = g.cities[c].specialty_options.iter().map(|&(s, class, mana)| (value(g, c, s, class, mana), s)).collect();
    let best = (0..worth.len()).max_by_key(|&i| (worth[i].0, std::cmp::Reverse(i)))?;
    crate::trace!(g, p, "{} takes perk {} ({:?})", g.cities[c].name, worth[best].1, worth);
    g.tel_decision(p, "specialty", name(worth[best].1), "value", i64::from(worth[best].0), || {
        format!("[{}]", worth.iter().map(|&(v, s)| format!("[\"{}\",{v}]", name(s))).collect::<Vec<_>>().join(","))
    });
    Some(best)
}

/// A perk's name in the telemetry.
fn name(s: u8) -> &'static str {
    match s {
        CLASS_XP => "CLASS_XP",
        WONDERS => "WONDERS",
        SETTLERS => "SETTLERS",
        GREAT_PEOPLE => "GREAT_PEOPLE",
        SAGES => "SAGES",
        CULTURE => "CULTURE",
        RELIGIONS => "RELIGIONS",
        NAVAL => "NAVAL",
        HEALING => "HEALING",
        MOVEMENT => "MOVEMENT",
        FOOD => "FOOD",
        POP_RUSH => "POP_RUSH",
        DRAFT => "DRAFT",
        GOLD_RUSH => "GOLD_RUSH",
        MANA => "MANA",
        DOUBLE_GROWTH => "DOUBLE_GROWTH",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Between the same offers, a city that lives by its specialists and one that builds wonders take
    /// different perks, whatever the order they are offered in.
    #[test]
    fn a_city_takes_the_perk_for_what_it_does() {
        let mut g = crate::testkit::one_landmass_game(4);
        let c = g.player_init_city(PlayerId(0), 5, 5, true, true);
        let sage = g.d.t::<SpecialistType>("SPECIALIST_SCIENTIST");
        let pick = |g: &mut Game, sages: i32, hammers: i32| {
            g.cities[c].free_specialist_count[sage] = sages;
            g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, hammers);
            let mut offers = vec![(SAGES, None, None), (WONDERS, None, None), (DRAFT, None, None)];
            let picks: Vec<u8> = (0..2)
                .map(|_| {
                    g.cities[c].specialty_options = offers.clone();
                    offers.reverse();
                    g.cities[c].specialty_options[choose(g, c).unwrap()].0
                })
                .collect();
            assert_eq!(picks[0], picks[1], "whatever the order");
            picks[0]
        };
        assert_eq!(pick(&mut g, 6, 2), SAGES);
        assert_eq!(pick(&mut g, 0, 40), WONDERS);
    }
}
