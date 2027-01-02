//! Keep a city, or part with it for good? (docs/AI.md, "Vassal states"; the owner, 2026-12-28:
//! a vassal is one way among several to pay for an empire, beside another government and
//! courthouses, and each way costs what the others would have brought.)
//!
//! A [`Plan`] is a government, a courthouse in each city where one pays for itself, and the cities
//! handed to a Dominion. Every plan is worth what the whole empire makes under it, a turn, over the
//! turns left in the game ([`Books::score`]): the output of the cities kept, less their
//! maintenance as that plan leaves it, the change of government with its anarchy, the courthouses'
//! hammers, and the research the cities handed over still bring us (`ffh_core::dominion`). Savings therefore do not add up twice (a
//! courthouse saves less under City States), and a city handed over costs all it would ever have
//! made. Cities are handed over only when the best plan that does so beats the best that does not.
//!
//! A city new to us is worth what it grows into: captured cities of every size made about as much as
//! each other 50 Quick turns after their capture, and a half of what their citizens would make
//! elsewhere at first (docs/AI_LOG.md, 2026-12-28; [`Books::grown`]).
//!
//! Not priced: the soldiers a vassal sends to our wars, and the free units that go
//! with a city's citizens. A conquered city's courthouse counts once its technology is known, not
//! while it is under research.

use ffh_core::controller::ConqueredCityQuestion;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::valuation as val;

/// A city as every plan sees it. Points are civic points a turn; gold is x100, before inflation
/// and before the government's modifiers.
struct Holding {
    city: CityId,
    population: i32,
    /// What it makes for us, and the research it would bring us as a Dominion's.
    worth: i64,
    research: i64,
    distance: i64,
    /// Its landmass, when no government center of ours is there (colony maintenance).
    colony: Option<AreaId>,
    /// The city's own maintenance modifier (its buildings).
    modifier: i32,
    /// The best building it can add against its maintenance: the modifier, the hammers left.
    courthouse: Option<(i32, i32)>,
    capital: bool,
}

/// A government a plan may run: what adopting it brings a turn apart from city maintenance, and
/// its maintenance modifiers in percent.
struct Government {
    /// The empire's part, and each city's (in the order of `Books::cities`; none for no change).
    gain: i64,
    by_city: Vec<i64>,
    distance: i64,
    count: i64,
}

impl Government {
    /// What it changes in a city new to us: as in our mean city but the capital.
    fn of_a_new_city(&self, books: &Books) -> i64 {
        let of: Vec<i64> = books.cities.iter().zip(&self.by_city).filter(|(h, _)| !h.capital).map(|(_, &v)| v).collect();
        if of.is_empty() { 0 } else { of.iter().sum::<i64>() / of.len() as i64 }
    }
}

/// What every plan of player `p` reads.
struct Books {
    p: PlayerId,
    cities: Vec<Holding>,
    /// Civic points for a gold a turn, and the inflated percent.
    gold_w: i64,
    inflated: i64,
    /// Turns left in the game: a lasting change is paid over them.
    turns: i64,
    /// What a grown city of ours makes a turn, the capital aside, and a citizen of ours; the turns a
    /// new city takes to grow.
    typical: i64,
    each: i64,
    growth: i64,
}

/// A new city grows into a typical one over this many horizons (x10): 50 turns at Quick.
const GROWTH_HORIZONS_X10: i64 = 25;
const HUNDRED: i64 = 100;

/// The turns the game is likely to last: the time limit, or the counter's 100 and the ending.
pub(crate) fn turns_left(g: &Game) -> i64 {
    crate::victory::turns_left(g).min(crate::victory::prep_turns(g)).max(1) as i64
}

/// What city `c` makes a turn (production, gold, research, culture), in civic points.
fn output(g: &Game, c: CityId, gold_w: i64) -> i64 {
    let production = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) as i64 * val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] as i64;
    production + commerce(g, c, gold_w) + g.city_commerce_rate_times100(c, CommerceType::COMMERCE_CULTURE) as i64 * val::BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_CULTURE.idx()] as i64 / 100
}

/// The share of its gold and research a Dominion's AI makes as research: 82% over the 561 turns of 15
/// Dominions in 12 games (docs/AI_LOG.md, 2027-01-02).
const DOMINION_RESEARCH_PERCENT: i64 = 80;

/// What city `c` would bring us a turn as a Dominion's, in civic points: its research is ours, its
/// gold its own.
fn dominion_research(g: &Game, c: CityId) -> i64 {
    let rate = |k: CommerceType| g.city_commerce_rate_times100(c, k) as i64;
    (rate(CommerceType::COMMERCE_GOLD) + rate(CommerceType::COMMERCE_RESEARCH)) * DOMINION_RESEARCH_PERCENT / HUNDRED
        * val::BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_RESEARCH.idx()] as i64 / HUNDRED
}

/// The part of [`output`] that is gold and research.
fn commerce(g: &Game, c: CityId, gold_w: i64) -> i64 {
    let rate = |k: CommerceType| g.city_commerce_rate_times100(c, k) as i64;
    (rate(CommerceType::COMMERCE_GOLD) * gold_w + rate(CommerceType::COMMERCE_RESEARCH) * val::BUILDING_COMMERCE_WEIGHTS[CommerceType::COMMERCE_RESEARCH.idx()] as i64) / 100
}

/// The best lasting cut of city `c`'s maintenance it can build now or once the technology under
/// research is known: the modifier, the hammers left.
fn courthouse(g: &Game, p: PlayerId, c: CityId) -> Option<(i32, i32)> {
    let next = g.player_get_current_research(p);
    g.d.buildings.iter_enumerated()
        .filter(|(_, info)| info.maintenance_modifier < 0)
        .filter(|(_, info)| info.building_class_type.is_some_and(|k| g.d.building_classes[k].max_global_instances <= 0 && g.d.building_classes[k].max_player_instances <= 0))
        .filter(|&(b, _)| g.cities[c].building_production[b] > 0 || g.city_can_construct_after_research(c, b, next.as_slice()))
        .map(|(b, info)| (info.maintenance_modifier, (g.city_production_needed_building(c, b) - g.cities[c].building_production[b]).max(0)))
        .min()
}

/// [`courthouse`] of a city `p` takes, still its old owner's: what `p` may build anywhere.
fn conquered_courthouse(g: &Game, p: PlayerId, c: CityId) -> Option<(i32, i32)> {
    // (As `city_civilization_type` will have it once the city is `p`'s.)
    let civ = g.cities[c].civ.filter(|_| g.players[p].assimilation).or(g.player_get_civilization_type(p))?;
    g.d.buildings.iter_enumerated()
        .filter(|(_, info)| info.maintenance_modifier < 0)
        .filter(|&(b, info)| info.building_class_type.is_some_and(|k| g.d.civ_building(civ, k) == Some(b) && g.d.building_classes[k].max_global_instances <= 0 && g.d.building_classes[k].max_player_instances <= 0))
        .filter(|&(b, _)| g.player_can_construct(p, b, false, false, false))
        .map(|(b, info)| (info.maintenance_modifier, g.player_get_production_needed_building(p, b)))
        .min()
}

/// The landmass of city `c`, when `p` has no government center there.
fn colony(g: &Game, p: PlayerId, c: CityId) -> Option<AreaId> {
    let area = g.city_area(c);
    let center = g.players[p].cities.iter().any(|&o| g.city_is_government_center(o) && g.city_area(o) == area);
    (!center && !g.is_option(GameOptionType::GAMEOPTION_NO_VASSAL_STATES)).then_some(area)
}

impl Books {
    /// `None` while every city is in disorder (anarchy): nothing shows what they make.
    fn new(g: &Game, p: PlayerId) -> Option<Self> {
        let gold_w = crate::empire::lasting_gold_weight(g, p) as i64;
        let pl = &g.players[p];
        let capital = g.player_get_capital_city(p);
        let own: Vec<CityId> = pl.cities.iter().copied().filter(|&c| !g.cities[c].outpost).collect();
        let calm: Vec<CityId> = own.iter().copied().filter(|&c| !g.city_is_disorder(c)).collect();
        let made = |of: &[CityId]| of.iter().map(|&c| output(g, c, gold_w)).sum::<i64>();
        let citizens: i64 = calm.iter().map(|&c| g.cities[c].population as i64).sum();
        if citizens == 0 {
            return None;
        }
        let growth = val::horizon(g) as i64 * GROWTH_HORIZONS_X10 / 10;
        let age = |c: CityId| (g.game_turn() - g.cities[c].game_turn_acquired) as i64;
        let grown: Vec<CityId> = calm.iter().copied().filter(|&c| Some(c) != capital && age(c) >= growth).collect();
        let each = made(&calm) * HUNDRED / citizens;
        // (With no such city yet, our mean city stands for it.)
        let typical = made(if grown.is_empty() { &calm } else { &grown }) / (if grown.is_empty() { calm.len() } else { grown.len() }) as i64;
        let mut books = Self { p, cities: Vec::new(), gold_w, inflated: (100 + g.player_calculate_inflation_rate(p).max(0)) as i64, turns: turns_left(g), typical, each, growth };
        let dm = (100 + pl.distance_maintenance_modifier).max(1) as i64;
        books.cities = own.iter().map(|&c| {
            let city = &g.cities[c];
            let now = if g.city_is_disorder(c) { each * city.population as i64 / HUNDRED } else { output(g, c, gold_w) };
            Holding {
                city: c,
                population: city.population,
                worth: books.grown(now, age(c)),
                research: dominion_research(g, c),
                distance: g.city_calculate_distance_maintenance_times100(c) as i64 * 100 / dm,
                colony: colony(g, p, c),
                modifier: city.maintenance_modifier,
                courthouse: courthouse(g, p, c),
                capital: Some(c) == capital,
            }
        }).collect();
        // A victory is what the whole empire's output is for: the city our bid for one is under way
        // in is worth that too.
        let empire: i64 = books.cities.iter().map(|h| h.worth).sum();
        let altar = crate::victory::altar_city(g, p).filter(|_| g.player_sides(p).mortal);
        for h in &mut books.cities {
            if altar == Some(h.city) || crate::victory::culture_city(g, h.city) {
                h.worth += empire;
            }
        }
        Some(books)
    }

    /// What a city that makes `now` a turn, ours for `age` turns, makes on average over the turns
    /// left: it grows evenly to a typical city of ours.
    fn grown(&self, now: i64, age: i64) -> i64 {
        let left = (self.growth - age).clamp(0, self.turns);
        if left == 0 || now >= self.typical {
            return now;
        }
        let reached = now + (self.typical - now) * left / (self.growth - age);
        ((now + reached) * left / 2 + reached * (self.turns - left)) / self.turns
    }

    /// City `c`, still its old owner's, as ours once `q`'s losses are paid.
    fn conquered(&self, g: &Game, c: CityId, q: &ConqueredCityQuestion) -> Holding {
        let city = &g.cities[c];
        let population = (city.population - q.keep_losses.population).max(1);
        let dm = (100 + g.players[self.p].distance_maintenance_modifier).max(1) as i64;
        let calm = (self.turns - q.keep_losses.occupation_turns as i64).max(0);
        Holding {
            city: c,
            population,
            worth: self.grown((self.each * population as i64 / HUNDRED / 2).min(self.typical), 0) * calm / self.turns,
            research: dominion_research(g, c),
            distance: g.player_distance_maintenance_times100(self.p, city.x, city.y, population, None) as i64 * 100 / dm,
            colony: colony(g, self.p, c),
            modifier: 0,
            courthouse: conquered_courthouse(g, self.p, c),
            capital: false,
        }
    }

    /// The maintenance of the cities `kept` under `gov`, in civic points a turn: each city's own,
    /// or with a courthouse and its hammers where that is less.
    fn maintenance(&self, g: &Game, gov: &Government, kept: &[&Holding]) -> i64 {
        let nm = (100 + g.players[self.p].num_cities_maintenance_modifier).max(1) as i64;
        kept.iter().map(|h| {
            let count = g.player_num_cities_maintenance_times100(self.p, h.population, kept.len() as i32) as i64 * 100 / nm;
            let distance = h.distance * gov.distance / 100;
            let colony = h.colony.map_or(0, |a| {
                let n = kept.iter().filter(|o| o.colony == Some(a)).count() as i32;
                g.player_colony_maintenance_times100(self.p, h.population, n, distance as i32) as i64
            });
            let base = distance + count * gov.count / 100 + colony;
            let pays = |modifier: i32| base * (100 + modifier).max(0) as i64 * self.inflated / 10_000 * self.gold_w / 100;
            let now = pays(h.modifier);
            let hammer = val::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] as i64;
            h.courthouse.map_or(now, |(modifier, hammers)| now.min(pays(h.modifier + modifier) + hammers as i64 * hammer / self.turns))
        }).sum()
    }

    /// What the empire makes a turn under `gov`, keeping `kept` and handing over `gone`.
    fn score(&self, g: &Game, gov: &Government, kept: &[&Holding], gone: &[&Holding]) -> i64 {
        let share = |h: &Holding| match self.cities.iter().position(|o| o.city == h.city) {
            Some(i) => gov.by_city.get(i).copied().unwrap_or(0),
            None => gov.of_a_new_city(self),
        };
        gov.gain + kept.iter().map(|&h| share(h)).sum::<i64>() + kept.iter().map(|h| h.worth).sum::<i64>() + gone.iter().map(|h| h.research).sum::<i64>() - self.maintenance(g, gov, kept)
    }

    /// The government we have, and each other one we may adopt now, or once the technology under
    /// research is known, and that a review of the civics would adopt (`empire::civics`).
    fn governments(&self, g: &Game) -> Vec<Government> {
        let p = self.p;
        let pl = &g.players[p];
        let d = g.d;
        let option = d.civics.iter().find(|i| i.num_cities_maintenance_modifier != 0 || i.distance_maintenance_modifier != 0).and_then(|i| i.civic_option_type);
        let current = option.and_then(|o| pl.civics[o]);
        let modifiers = |c: Option<CivicType>| c.map_or((0, 0), |c| (d.civics[c].distance_maintenance_modifier, d.civics[c].num_cities_maintenance_modifier));
        let (cd, cn) = modifiers(current);
        let at = |civic, gain, by_city| {
            let (di, nu) = modifiers(civic);
            Government { gain, by_city, distance: (100 + pl.distance_maintenance_modifier - cd + di).max(0) as i64, count: (100 + pl.num_cities_maintenance_modifier - cn + nu).max(0) as i64 }
        };
        let mut out = vec![at(current, 0, Vec::new())];
        let (Some(option), Some(now)) = (option, current) else { return out };
        let value = |c| crate::empire::civic_value(g, p, c) as i64;
        // (The maintenance a civic's value counts is taken out: the plan counts its own.)
        let saved = |c| crate::finance::civic_maintenance_x100(g, p, c) as i64 * crate::empire::value_gold_weight(g, p, c) as i64 / 100;
        // (What a government changes in a city goes with the city.)
        let in_cities = |c| -> Vec<i64> {
            let of = crate::empire::civic_city_values(g, p, c);
            pl.cities.iter().zip(of).filter(|(&o, _)| !g.cities[o].outpost).map(|(_, v)| v as i64).collect()
        };
        let least = crate::traits::civic_cadence(g, p).map_or_else(|| crate::empire::switch_gain(g, p), |o| o.value.1) as i64;
        let had = value(now);
        let had_in_cities = in_cities(now);
        let next = g.player_get_current_research(p);
        for (c, info) in d.civics.iter_enumerated() {
            if c == now || info.civic_option_type != Some(option) || !crate::empire::civic_open(g, p, c, next) {
                continue;
            }
            let mut new = pl.civics.clone();
            new[option] = Some(c);
            let anarchy = crate::empire::anarchy_cost(g, p, &new) as i64;
            let gain = value(c) - had;
            if gain - anarchy > least {
                let by_city: Vec<i64> = in_cities(c).iter().zip(&had_in_cities).map(|(new, old)| new - old).collect();
                let whole = gain - by_city.iter().sum::<i64>() + saved(c) - saved(now) - anarchy * crate::empire::civic_held(g) as i64 / self.turns;
                out.push(at(Some(c), whole, by_city));
            }
        }
        out
    }
}

/// The cities `p` does best to hand to a vassal of its own ([`Game::player_form_vassal`]), at least
/// `least`; `None` when its best plan keeps them all.
pub fn hand_over(g: &Game, p: PlayerId, least: usize) -> Option<Vec<CityId>> {
    let books = Books::new(g, p)?;
    let all: Vec<&Holding> = books.cities.iter().collect();
    let mut out: Vec<&Holding> = all.iter().copied().filter(|h| !h.capital && !g.city_raze_protected(h.city)).collect();
    if out.len() < least {
        return None;
    }
    // What a city is worth to us at our own government, with every city counted.
    let stay = Government { gain: 0, by_city: Vec::new(), distance: (100 + g.players[p].distance_maintenance_modifier).max(0) as i64, count: (100 + g.players[p].num_cities_maintenance_modifier).max(0) as i64 };
    let whole = books.maintenance(g, &stay, &all);
    out.sort_by_cached_key(|h| {
        let rest: Vec<&Holding> = all.iter().copied().filter(|o| o.city != h.city).collect();
        (h.worth - h.research - (whole - books.maintenance(g, &stay, &rest)), h.city)
    });
    let split = |n: usize| -> (Vec<&Holding>, Vec<&Holding>) { all.iter().copied().partition(|h| !out[..n].iter().any(|o| o.city == h.city)) };
    // (Most empires' cheapest hand-over loses at once: no civic is valued then.)
    let best = |gov: &Government| (least..=out.len()).map(|n| {
        let (kept, gone) = split(n);
        (books.score(g, gov, &kept, &gone), std::cmp::Reverse(n))
    }).max();
    if best(&stay)?.0 <= books.score(g, &stay, &all, &[]) {
        return None;
    }
    let governments = books.governments(g);
    let keep = governments.iter().map(|gov| books.score(g, gov, &all, &[])).max()?;
    let (score, std::cmp::Reverse(n)) = governments.iter().filter_map(best).max()?;
    crate::trace!(g, p, "city plans: keep all {}, hand over {} cities {} ({} governments, {} turns, gold at {})", keep, n, score, governments.len(), books.turns, books.gold_w);
    (score > keep).then(|| out[..n].iter().map(|h| h.city).collect())
}

/// Does conqueror `p` do better to keep city `c` than to hand it to a vassal?
pub fn keeps(g: &Game, p: PlayerId, c: CityId, q: &ConqueredCityQuestion) -> bool {
    let Some(books) = Books::new(g, p) else { return true };
    let new = books.conquered(g, c, q);
    let without: Vec<&Holding> = books.cities.iter().collect();
    let with: Vec<&Holding> = without.iter().copied().chain([&new]).collect();
    let best = |kept: &[&Holding], gone: &[&Holding], governments: &[Government]| governments.iter().map(|gov| books.score(g, gov, kept, gone)).max().unwrap_or(i64::MIN);
    let pl = &g.players[p];
    let stay = [Government { gain: 0, by_city: Vec::new(), distance: (100 + pl.distance_maintenance_modifier).max(0) as i64, count: (100 + pl.num_cities_maintenance_modifier).max(0) as i64 }];
    if best(&with, &[], &stay) >= best(&without, &[&new], &stay) {
        return true;
    }
    let governments = books.governments(g);
    let (keep, give) = (best(&with, &[], &governments), best(&without, &[&new], &governments));
    crate::trace!(g, p, "city plans: conquered {:?} size {}: keep {}, hand over {} (worth {}, {} turns, gold at {})", c, new.population, keep, give, new.worth, books.turns, books.gold_w);
    keep >= give
}
