//! True Wonders and the Armageddon deck ([`doom`]) (docs/CARDS.md).
//!
//! **True Wonders.** Each True Wonder is a card tech (`TechInfo::card.is_some()`) that grants a
//! persistent empire or city benefit (buildings, units, promotions, improvements, civics, rituals,
//! or passives — one-shot world spells and new-civ spawners are exiled, docs/EXILED_CARDS.md).
//!
//! At map generation ([`Game::place_wonder_strongholds`]), a scaled number of barbarian
//! strongholds of varying strength (Band I, II, III) are founded across the map, each staffed
//! with garrison-locked defenders (`UNITAI_CITY_DEFENSE`) and housing one unique True Wonder
//! (`City::wonder`). Holding the city grants the wonder's tech to a non-barbarian team; losing
//! the city transfers the wonder to the new owner (or revokes it if razed), reverting any civic
//! that depended on it.

pub mod doom;
pub mod doom_cards;

use crate::game::Game;
use crate::ids::*;
use crate::log::{LogMark, LogTag};
use ffh_data::*;

/// Card techs exiled from the True Wonder pool for being over-gated, dull stat sticks,
/// high-micro, or city-local defense buildings that clash with capturable strongholds
/// (docs/EXILED_CARDS.md).
const EXILED_WONDERS: &[&str] = &[
    // Over-gated / dead on arrival
    "TECH_CARD_GOLEMS_OF_THE_EARTHMOTHER",
    "TECH_CARD_TEMPLAR",
    "TECH_CARD_PILLAR_OF_DAWN",
    // Non-national city-local defense buildings
    "TECH_CARD_UNCONQUERED_CITY",
    "TECH_CARD_MOAT",
    "TECH_CARD_THUNDERHEAD_TOWER",
    "TECH_CARD_HARBOR_CHAIN",
    "TECH_CARD_LAST_STAND_HYMN",
    // Plain stat sticks / spreadsheet civics
    "TECH_CARD_ACADEMY_OF_WAR",
    "TECH_CARD_ADMIRALTY",
    "TECH_CARD_SANCTIFIED_STEEL",
    "TECH_CARD_AGARES_WELL",
    "TECH_CARD_STOICISM",
    "TECH_CARD_GOLD_STANDARD",
    "TECH_CARD_MUSTER",
    // Fiddly / micro-heavy / gimmicky
    "TECH_CARD_PIONEERS",
    "TECH_CARD_TRENCH",
    "TECH_CARD_WAYSIDE_SHRINES",
    "TECH_CARD_TIDECALL_OF_DANALIN",
    "TECH_CARD_WHEELED_CITY",
];

/// Whether `tech` is an active True Wonder (a card tech with a persistent benefit, excluding
/// one-shot world spells, new-civ spawners, and the exiled Tier C cards in docs/EXILED_CARDS.md).
pub fn is_true_wonder(d: &GameData, tech: TechType) -> bool {
    d.techs[tech].card.is_some()
        && !d.spells.iter().any(|s| s.tech_prereq == Some(tech) && (s.once || s.global))
        && !EXILED_WONDERS.contains(&d.techs[tech].base.type_.as_str())
}

/// The National or World Wonder building housed directly inside a True Wonder's stronghold, if
/// `tech` unlocks one (`max_player_instances == 1 || max_global_instances == 1`). Such buildings
/// are pre-built in the barbarian stronghold at mapgen, cannot be built elsewhere while placed,
/// and are always preserved when the city is captured.
pub fn wonder_building(d: &GameData, tech: TechType) -> Option<BuildingType> {
    if !is_true_wonder(d, tech) {
        return None;
    }
    d.buildings.keys().find(|&b| {
        let info = &d.buildings[b];
        if info.prereq_and_tech != Some(tech) {
            return false;
        }
        info.building_class_type.is_some_and(|bc| {
            let cls = &d.building_classes[bc];
            cls.max_player_instances == 1 || cls.max_global_instances == 1
        })
    })
}

/// The strength tier (1, 2, or 3) of a True Wonder (`CardInfo::band`).
pub fn wonder_band(d: &GameData, tech: TechType) -> i32 {
    d.techs[tech].card.as_ref().map_or(0, |c| c.band)
}

/// What a barbarian True Wonder stronghold of one strength tier is given at map generation
/// ([`stronghold_tier`]).
pub struct StrongholdTier {
    /// The city's population.
    pub pop: i32,
    /// Buildings placed in it (type names).
    pub buildings: &'static [&'static str],
    /// Its defenders (unit type name, count), created in this order as `UNITAI_CITY_DEFENSE`.
    pub defenders: &'static [(&'static str, usize)],
    /// Promotions every defender is given (type names).
    pub promos: &'static [&'static str],
}

impl StrongholdTier {
    /// The number of defenders the tier places.
    pub fn num_defenders(&self) -> i32 {
        self.defenders.iter().map(|&(_, n)| n as i32).sum()
    }
}

/// The stronghold staffing of tier `band` (1, 2, or 3; any other band is staffed as tier 3).
pub fn stronghold_tier(band: i32) -> StrongholdTier {
    match band {
        1 => StrongholdTier {
            pop: 2,
            buildings: &["BUILDING_PALISADE"],
            defenders: &[("UNIT_WARRIOR", 2), ("UNIT_ARCHER", 1)],
            promos: &["PROMOTION_CITY_GARRISON1"],
        },
        2 => StrongholdTier {
            pop: 4,
            buildings: &["BUILDING_WALLS"],
            defenders: &[("UNIT_AXEMAN", 2), ("UNIT_ARCHER", 2), ("UNIT_ADEPT", 1)],
            promos: &["PROMOTION_COMBAT1", "PROMOTION_CITY_GARRISON1"],
        },
        _ => StrongholdTier {
            pop: 6,
            buildings: &["BUILDING_WALLS", "BUILDING_MAGE_GUILD"],
            defenders: &[("UNIT_CHAMPION", 2), ("UNIT_HILL_GIANT", 1), ("UNIT_LONGBOWMAN", 2), ("UNIT_MAGE", 1)],
            promos: &["PROMOTION_COMBAT2", "PROMOTION_CITY_GARRISON2"],
        },
    }
}

/// The default (starting, tech-free) civic of `option`, used to revert a player's civic when
/// their team loses the True Wonder that enabled it.
fn default_civic_for_option(d: &GameData, option: CivicOptionType) -> Option<CivicType> {
    d.civics
        .keys()
        .find(|&c| d.civics[c].civic_option_type == Some(option) && d.civics[c].tech_prereq.is_none() && d.civics[c].prereq_civilization.is_none())
}

impl Game {
    /// The True Wonder housed in city `c`, if any.
    #[inline]
    pub fn city_wonder(&self, c: CityId) -> Option<TechType> {
        self.cities[c].wonder
    }

    /// The staff of city `c` as a True Wonder stronghold, the garrison map generation gives it:
    /// its tier's defenders ([`stronghold_tier`]) and the handicap's `barbarian_initial_defenders`
    /// (`player_found`). `None` when `c` holds no True Wonder.
    pub fn city_stronghold_staff(&self, c: CityId) -> Option<i32> {
        let wonder = self.cities[c].wonder?;
        Some(stronghold_tier(wonder_band(self.d, wonder)).num_defenders() + self.d.handicaps[self.handicap].barbarian_initial_defenders)
    }

    /// Whether city `c` is a stronghold: a barbarian city that holds a True Wonder. It changes
    /// hands only by capture, or by Rantine's Convert City, which consumes him (docs/CARDS.md,
    /// section 1).
    pub fn city_is_stronghold(&self, c: CityId) -> bool {
        self.cities[c].wonder.is_some() && self.player_is_barbarian(self.cities[c].owner)
    }

    /// Whether unit `u` belongs to the garrison of city `c` as a barbarian True Wonder
    /// stronghold: `c` holds a True Wonder and is barbarian, `u` is its owner's, holds the city
    /// (`UNITAI_CITY_DEFENSE`) and is no city guard. (`u` is not checked to stand in `c`.)
    pub fn unit_is_stronghold_garrison(&self, c: CityId, u: UnitId) -> bool {
        self.city_is_stronghold(c)
            && self.units[u].owner == self.cities[c].owner
            && self.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)
            && !self.unit_is_city_guard(u)
    }

    /// The garrison of city `c` as a barbarian True Wonder stronghold: the units on its plot
    /// that [`Game::unit_is_stronghold_garrison`] counts (0 for any other city).
    pub fn city_stronghold_garrison(&self, c: CityId) -> i32 {
        let plot = self.city_plot(c);
        self.map.plots[plot].units.iter().filter(|&&u| self.unit_is_stronghold_garrison(c, u)).count() as i32
    }

    /// Whether `wonder` is already housed in any living city in the world.
    pub fn wonder_placed(&self, wonder: TechType) -> bool {
        self.cities.iter().any(|(_, c)| c.wonder == Some(wonder))
    }

    /// Whether a non-barbarian member of `team` currently holds a living city housing `wonder`.
    pub fn team_holds_wonder(&self, team: TeamId, wonder: TechType) -> bool {
        if self.team_is_barbarian(team) {
            return false;
        }
        self.cities
            .iter()
            .any(|(_, c)| c.wonder == Some(wonder) && !self.player_is_barbarian(c.owner) && self.players[c.owner].team == team)
    }

    /// Synchronizes `team`'s ownership of True Wonder `wonder` after a city changes hands or is
    /// destroyed. Barbarians guard strongholds without claiming their empire-wide tech.
    pub fn team_sync_wonder(&mut self, team: TeamId, wonder: TechType, actor: Option<PlayerId>, city_name: &str, at: Option<(i32, i32)>) {
        if self.team_is_barbarian(team) {
            return;
        }
        let d = self.d;
        let should_have = self.team_holds_wonder(team, wonder);
        let has = self.teams[team].has_tech[wonder];
        let wname = d.text.name(&d.techs[wonder].base.description).to_string();
        let turn = self.game_turn();

        if should_have && !has {
            self.team_set_has_tech(team, wonder, true, actor, false, true);
            if let Some(p) = actor {
                if let Some(religion) = d.techs[wonder].card.as_ref().and_then(|c| c.religion) {
                    self.player_spread_card_religion(p, religion, 3);
                }
            }
            if self.log.enabled {
                let target = actor.or_else(|| self.team_get_leader_id(team));
                if let Some(pos) = at {
                    self.log.msg_marked(turn, target, pos, LogMark::City, LogTag::None, || format!("Wonder gained with {city_name}: {wname}."));
                } else {
                    self.log.msg(turn, target, || format!("Wonder gained with {city_name}: {wname}."));
                }
            }
        } else if !should_have && has {
            self.team_set_has_tech(team, wonder, false, None, false, false);
            // Revert any civic that required this True Wonder.
            let members: Vec<PlayerId> = self.player_ids().filter(|&p| self.players[p].alive && self.players[p].team == team).collect();
            for p in members {
                for opt in d.civic_options.keys() {
                    if let Some(cur) = self.players[p].civics[opt] {
                        if d.civics[cur].tech_prereq == Some(wonder) {
                            let fallback = default_civic_for_option(d, opt);
                            self.player_set_civics(p, opt, fallback);
                        }
                    }
                }
            }
            if self.log.enabled {
                let target = actor.or_else(|| self.team_get_leader_id(team));
                if let Some(pos) = at {
                    self.log.msg_marked(turn, target, pos, LogMark::City, LogTag::None, || format!("Wonder lost with {city_name}: {wname}."));
                } else {
                    self.log.msg(turn, target, || format!("Wonder lost with {city_name}: {wname}."));
                }
            }
        }
    }

    /// Do this game's options leave the True Wonder `t` without any effect, so that no stronghold
    /// holds it: the Orrery of Ceridwen without the Armageddon counter, False Colours where war and
    /// peace never change, the Herald of Agares without the Ashen Veil.
    pub fn wonder_barred_by_options(&self, t: TechType) -> bool {
        let d = self.d;
        match d.techs[t].base.type_.as_str() {
            "TECH_CARD_ORRERY_OF_CERIDWEN" => self.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER),
            "TECH_CARD_FALSE_COLOURS" => {
                self.is_option(GameOptionType::GAMEOPTION_ALWAYS_PEACE) || self.is_option(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE)
            }
            "TECH_CARD_HERALD_OF_AGARES" => self.is_religion_disabled(d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL")),
            _ => false,
        }
    }

    /// The True Wonders a new stronghold of tier `band` may hold: not placed yet, and of some use in
    /// this game.
    fn wonder_stronghold_pool(&self, band: i32) -> Vec<TechType> {
        let d = self.d;
        d.techs.keys().filter(|&t| is_true_wonder(d, t) && wonder_band(d, t) == band && !self.wonder_placed(t) && !self.wonder_barred_by_options(t)).collect()
    }

    /// Founds and staffs a barbarian True Wonder stronghold at `(x, y)` housing `wonder` of tier
    /// `band`.
    pub(crate) fn found_wonder_stronghold(&mut self, x: i32, y: i32, wonder: TechType, band: i32) -> Option<CityId> {
        let barbarian = self.barbarian_player();
        let c = self.player_found_stronghold(barbarian, x, y, wonder)?;
        self.staff_wonder_stronghold(c, band);
        Some(c)
    }

    /// Places fully-staffed barbarian strongholds housing True Wonders across the map during
    /// `set_initial_items` (skipped under `GAMEOPTION_NO_BARBARIANS`).
    pub fn place_wonder_strongholds(&mut self) {
        if self.is_option(GameOptionType::GAMEOPTION_NO_BARBARIANS) {
            return;
        }
        let civs = self.civ_player_ids().filter(|&p| self.players[p].alive).count();
        if civs == 0 {
            return;
        }
        let total = (civs + 2).clamp(3, 12);
        let t3 = (total / 4).max(1);
        let t2 = ((total - t3) / 2).max(1);
        let t1 = total - t2 - t3;

        for (band, count) in [(1, t1), (2, t2), (3, t3)] {
            for _ in 0..count {
                let pool = self.wonder_stronghold_pool(band);
                if pool.is_empty() {
                    break;
                }
                let Some(plot) = self.find_wonder_stronghold_plot(band) else {
                    break;
                };
                let pick = self.soren_rand_num(pool.len() as i32, "Wonder Stronghold Pick") as usize;
                let wonder = pool[pick];
                let (x, y) = self.map.xy(plot);
                self.found_wonder_stronghold(x, y, wonder, band);
            }
        }
    }

    /// Picks a fair, well-spaced land plot for a barbarian wonder stronghold of tier `band`
    /// (1, 2, or 3). Falls back to relaxed spacing on tiny maps.
    fn find_wonder_stronghold_plot(&mut self, band: i32) -> Option<PlotIdx> {
        let (min_start, min_city) = match band {
            1 => (8, 6),
            2 => (9, 6),
            _ => (11, 6),
        };
        self.find_wonder_stronghold_plot_with(band, min_start, min_city)
            .or_else(|| self.find_wonder_stronghold_plot_with(band, min_start.min(8), 4))
    }

    fn find_wonder_stronghold_plot_with(&mut self, band: i32, min_start_dist: i32, min_city_dist: i32) -> Option<PlotIdx> {
        let d = self.d;
        let barbarian = self.barbarian_player();
        let bonus_mana = d.defines.bonus_mana;
        let starts: Vec<PlotIdx> = self
            .civ_player_ids()
            .filter(|&p| self.players[p].alive)
            .filter_map(|p| self.player_get_starting_plot(p))
            .collect();
        let existing_cities: Vec<PlotIdx> = self.cities.iter().map(|(_, c)| self.map.plot_xy(c.x, c.y).unwrap()).collect();

        let mut best_value = i32::MIN;
        let mut best_plot = None;

        for p in self.map.plot_ids() {
            if self.plot_is_water(p)
                || self.plot_is_impassable(p)
                || self.plot_is_city(p, false, None)
                || self.map.plots[p].improvement_type.is_some()
                || self.map.plots[p].found_disabled
                || self.plot_get_bonus_type(p, None).is_some_and(|b| b.i() == bonus_mana || crate::mana::is_mana(d, b))
            {
                continue;
            }
            let (x, y) = self.map.xy(p);

            // Enforce minimum distance from every civ's starting plot and record the two nearest
            // starts so Band 1/2 favour genuinely contested mid-ground between civilizations.
            let mut nearest_start = i32::MAX;
            let mut second_start = i32::MAX;
            let mut too_close = false;
            for &s in &starts {
                let (sx, sy) = self.map.xy(s);
                let dist = self.plot_distance(x, y, sx, sy);
                if dist < min_start_dist {
                    too_close = true;
                    break;
                }
                if dist < nearest_start {
                    second_start = nearest_start;
                    nearest_start = dist;
                } else if dist < second_start {
                    second_start = dist;
                }
            }
            if too_close {
                continue;
            }

            // Enforce minimum distance from existing cities/strongholds.
            if existing_cities.iter().any(|&cp| {
                let (cx, cy) = self.map.xy(cp);
                self.plot_distance(x, y, cx, cy) < min_city_dist
            }) {
                continue;
            }

            let mut value = self.player_ai_found_value(barbarian, x, y, d.defines.min_barbarian_city_starting_distance, false, &[]);
            if value <= 0 {
                continue;
            }
            // Band 1/2 favour contested mid-ground (near two civs' starts); Band 3 favours remote
            // wilderness.
            if nearest_start < i32::MAX {
                let contest = if second_start < i32::MAX { (14 - (second_start - nearest_start)).max(0) * 12 } else { 0 };
                value += match band {
                    1 => (14 - (nearest_start - 8).abs()).max(0) * 15 + contest,
                    2 => (16 - (nearest_start - 11).abs()).max(0) * 15 + contest,
                    _ => nearest_start.min(24) * 12,
                };
            }
            value += self.soren_rand_num(200, "Wonder Stronghold Plot");
            if value > best_value {
                best_value = value;
                best_plot = Some(p);
            }
        }
        best_plot
    }

    /// Populates, fortifies, and staffs barbarian wonder stronghold `c` according to its strength
    /// tier `band` (1, 2, or 3). Defenders use `UNITAI_CITY_DEFENSE` so the barbarian AI holds
    /// them in the city.
    fn staff_wonder_stronghold(&mut self, c: CityId, band: i32) {
        let d = self.d;
        let barbarian = self.barbarian_player();
        let (x, y) = (self.cities[c].x, self.cities[c].y);

        let StrongholdTier { pop, buildings, defenders, promos } = stronghold_tier(band);

        self.city_set_population(c, pop);
        for &bname in buildings {
            if let Some(b) = d.ty::<BuildingType>(bname) {
                self.city_set_num_real_building(c, b, 1);
            }
        }
        // If this True Wonder is a National or World Wonder building, house it directly inside
        // the stronghold (before syncing guards, so Living Walls upgrades guards to Treants).
        if let Some(wb) = self.cities[c].wonder.and_then(|w| wonder_building(d, w)) {
            self.city_set_num_real_building(c, wb, 1);
        }
        self.city_sync_guard_type(c);

        for &(uname, count) in defenders {
            let Some(ut) = d.ty::<UnitType>(uname) else { continue };
            for _ in 0..count {
                let u = self.player_init_unit(barbarian, ut, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
                for &pname in promos {
                    if let Some(pr) = d.ty::<PromotionType>(pname) {
                        self.unit_set_has_promotion(u, pr, true);
                    }
                }
            }
        }
    }

    /// Spreads `religion` to `n` of `p`'s cities that lack it, the most populous first (ties: the
    /// lower city id).
    pub fn player_spread_card_religion(&mut self, p: PlayerId, religion: ReligionType, n: usize) {
        let mut cities: Vec<CityId> =
            self.players[p].cities.iter().copied().filter(|&c| !self.cities[c].has_religion[religion]).collect();
        cities.sort_by_key(|&c| (std::cmp::Reverse(self.cities[c].population), c));
        for c in cities.into_iter().take(n) {
            self.city_set_has_religion(c, religion, true, true, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::GameSetup;

    fn game() -> Game {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5));
        g.game_init();
        g
    }

    #[test]
    fn true_wonder_pool_excludes_one_shot_world_spells_and_exiled_tier_c() {
        let d = ffh_data::global();
        let wonders: Vec<TechType> = d.techs.keys().filter(|&t| is_true_wonder(d, t)).collect();
        assert_eq!(wonders.len(), 53, "expected 53 curated True Wonders, got {}", wonders.len());
        for &t in &wonders {
            assert!(d.techs[t].disable, "{}: a True Wonder is not researched", d.techs[t].base.type_);
            assert!((1..=3).contains(&wonder_band(d, t)), "{}: band is 1..=3", d.techs[t].base.type_);
            assert!(
                !d.spells.iter().any(|s| s.tech_prereq == Some(t) && (s.once || s.global)),
                "{}: one-shot world spells are exiled",
                d.techs[t].base.type_
            );
        }
        // Spot-check exiled vs kept.
        assert!(!is_true_wonder(d, d.t::<TechType>("TECH_CARD_STARMETAL_METEOR")));
        assert!(!is_true_wonder(d, d.t::<TechType>("TECH_CARD_PATRIAN_AWAKENING")));
        assert!(!is_true_wonder(d, d.t::<TechType>("TECH_CARD_GOLEMS_OF_THE_EARTHMOTHER")));
        assert!(!is_true_wonder(d, d.t::<TechType>("TECH_CARD_ACADEMY_OF_WAR")));
        assert!(!is_true_wonder(d, d.t::<TechType>("TECH_CARD_UNCONQUERED_CITY")));
        assert!(is_true_wonder(d, d.t::<TechType>("TECH_CARD_ELEMENTAL_FOUNDRY")));
        assert!(is_true_wonder(d, d.t::<TechType>("TECH_CARD_LIVING_WALLS")));
        assert!(!is_true_wonder(d, d.t::<TechType>("TECH_CARD_MAGOCRACY")));
    }

    #[test]
    fn wonder_strongholds_spawn_across_tiers_with_garrison_defenders() {
        let g = game();
        let barbarian = g.barbarian_player();
        let strongholds: Vec<CityId> = g.players[barbarian].cities.iter().copied().filter(|&c| g.cities[c].wonder.is_some()).collect();
        assert!(!strongholds.is_empty(), "barbarian wonder strongholds spawn at game init");
        let mut seen = Vec::new();
        for c in strongholds {
            let w = g.cities[c].wonder.unwrap();
            assert!(is_true_wonder(g.d, w));
            assert!(!seen.contains(&w), "each wonder is unique on the map");
            seen.push(w);
            if let Some(wb) = wonder_building(g.d, w) {
                assert!(g.city_num_building(c, wb) > 0, "stronghold {} holds its wonder building directly", g.cities[c].name);
            }
            let plot = g.city_plot(c);
            let defenders = g.map.plots[plot]
                .units
                .iter()
                .filter(|&&u| g.units[u].owner == barbarian && g.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE))
                .count();
            assert!(defenders >= 3, "stronghold {} is staffed with garrison defenders", g.cities[c].name);
        }
    }

    /// The staff is the garrison map generation places: every stronghold of a fresh game, and one
    /// founded and staffed by hand for each band, has a garrison equal to its staff. A barbarian
    /// city without a True Wonder has no staff and no garrison.
    #[test]
    fn stronghold_garrison_equals_staff() {
        let mut g = game();
        let d = g.d;
        let barbarian = g.barbarian_player();
        let placed: Vec<CityId> = g.players[barbarian].cities.iter().copied().filter(|&c| g.cities[c].wonder.is_some()).collect();
        assert!(!placed.is_empty());
        for &c in &placed {
            assert_eq!(Some(g.city_stronghold_garrison(c)), g.city_stronghold_staff(c), "stronghold {}", g.cities[c].name);
        }
        let free_plot = |g: &Game| {
            g.map
                .plot_ids()
                .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && g.player_can_found(barbarian, g.map.xy(t).0, g.map.xy(t).1, false))
                .expect("a free land plot")
        };
        let plot = free_plot(&g);
        let (x, y) = g.map.xy(plot);
        g.player_found(barbarian, x, y);
        let plain = g.map.plots[plot].plot_city.expect("founded");
        assert_eq!(g.city_stronghold_staff(plain), None);
        assert_eq!(g.city_stronghold_garrison(plain), 0);
        for band in 1..=3 {
            let wonder = d.techs.keys().find(|&t| is_true_wonder(d, t) && wonder_band(d, t) == band && !g.wonder_placed(t)).expect("a free wonder");
            let plot = free_plot(&g);
            let (x, y) = g.map.xy(plot);
            let c = g.found_wonder_stronghold(x, y, wonder, band).expect("founded");
            let staff = g.city_stronghold_staff(c).unwrap();
            assert_eq!(staff, stronghold_tier(band).num_defenders() + d.handicaps[g.handicap].barbarian_initial_defenders);
            assert_eq!(g.city_stronghold_garrison(c), staff, "band {band}");
            // No stray roaming Orc Warrior or Weak Orc Archers from ev_city_built.
            let weak = d.t::<PromotionType>("PROMOTION_WEAK");
            for &u in &g.map.plots[plot].units {
                if g.units[u].owner == barbarian && !g.unit_is_city_guard(u) {
                    assert_eq!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE), "band {band}: no roaming attacker");
                    assert!(!g.units[u].has_promotion[weak], "band {band}: no Weak Orc Archers");
                }
            }
        }
    }

    #[test]
    fn sorcery_alone_unlocks_magocracy_and_losing_a_wonder_does_not_revoke_it() {
        let mut g = game();
        let d = g.d;
        let civic = d.t::<CivicType>("CIVIC_MAGOCRACY");
        let gov = d.t::<CivicOptionType>("CIVICOPTION_GOVERNMENT");
        let sorcery = d.t::<TechType>("TECH_SORCERY");
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let t0 = g.players[p0].team;
        let t1 = g.players[p1].team;

        assert_eq!(d.civics[civic].tech_prereq, Some(sorcery));
        assert!(!g.player_can_do_civics(p0, Some(civic)));
        g.team_set_has_tech(t0, sorcery, true, Some(p0), false, false);
        assert!(!g.teams[t0].has_tech[d.t::<TechType>("TECH_ARCANE_LORE")]);
        assert!(g.player_can_do_civics(p0, Some(civic)));
        g.player_set_civics(p0, gov, Some(civic));

        let barb_city = found_stronghold(&mut g);
        let plot = g.city_plot(barb_city);
        let wonder = g.cities[barb_city].wonder.unwrap();
        g.city_set_population(barb_city, 2);
        g.player_acquire_city(p0, barb_city, true, false, true);
        let c0 = g.map.plots[plot].plot_city.unwrap();
        assert_eq!(g.cities[c0].wonder, Some(wonder));
        assert!(g.teams[t0].has_tech[wonder]);

        g.city_set_population(c0, 2);
        g.player_acquire_city(p1, c0, true, false, true);
        let c1 = g.map.plots[plot].plot_city.unwrap();
        assert_eq!(g.cities[c1].wonder, Some(wonder));
        assert!(!g.teams[t0].has_tech[wonder]);
        assert!(g.teams[t1].has_tech[wonder]);
        assert_eq!(g.players[p0].civics[gov], Some(civic));
        assert!(!g.player_can_do_civics(p1, Some(civic)));

        g.city_kill(c1, true);
        assert!(!g.teams[t1].has_tech[wonder]);
    }

    #[test]
    fn loading_a_retired_magocracy_wonder_preserves_the_city_and_checks_sorcery() {
        let mut g = game();
        let d = g.d;
        let p = PlayerId(0);
        let team = g.players[p].team;
        let old = d.t::<TechType>("TECH_CARD_MAGOCRACY");
        let civic = d.t::<CivicType>("CIVIC_MAGOCRACY");
        let gov = d.t::<CivicOptionType>("CIVICOPTION_GOVERNMENT");
        let c = found_barbarian_city(&mut g);
        let plot = g.city_plot(c);
        g.city_set_population(c, 2);
        g.cities[c].wonder = Some(old);
        let neutral = Game::load(d, &g.save()).unwrap();
        assert_eq!(neutral.cities[c].wonder, None);
        g.player_acquire_city(p, c, true, false, true);
        let held = g.map.plots[plot].plot_city.unwrap();
        assert!(g.teams[team].has_tech[old]);
        g.player_set_civics(p, gov, Some(civic));
        for knows_sorcery in [false, true] {
            if knows_sorcery {
                g.team_set_has_tech(team, d.t("TECH_SORCERY"), true, Some(p), false, false);
            }
            let loaded = Game::load(d, &g.save()).unwrap();
            assert_eq!(loaded.cities[held].wonder, None);
            assert!(!loaded.teams[team].has_tech[old]);
            assert_eq!(loaded.players[p].civics[gov] == Some(civic), knows_sorcery);
            assert_eq!(loaded.player_can_do_civics(p, Some(civic)), knows_sorcery);
            let bytes = loaded.save();
            assert_eq!(Game::load(d, &bytes).unwrap().save(), bytes);
        }
    }

    /// A barbarian city founded by hand on a free land plot (founding distances respected).
    fn found_barbarian_city(g: &mut Game) -> CityId {
        let barbarian = g.barbarian_player();
        let plot = g
            .map
            .plot_ids()
            .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && g.player_can_found(barbarian, g.map.xy(t).0, g.map.xy(t).1, false))
            .expect("a free land plot");
        let (x, y) = g.map.xy(plot);
        g.player_found(barbarian, x, y);
        g.map.plots[plot].plot_city.expect("founded")
    }

    /// No stronghold holds a Wonder the game's options leave without any effect; the others stay in
    /// the draw (the entity audit, F1904).
    #[test]
    fn a_wonder_the_options_make_useless_is_not_placed() {
        use GameOptionType as O;
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5));
        let pool = |g: &Game| -> Vec<TechType> { (1..=3).flat_map(|band| g.wonder_stronghold_pool(band)).collect() };
        let all = pool(&g);
        assert_eq!(all.len(), 53);
        for (option, name) in [
            (O::GAMEOPTION_NO_GLOBAL_COUNTER, "TECH_CARD_ORRERY_OF_CERIDWEN"),
            (O::GAMEOPTION_ALWAYS_PEACE, "TECH_CARD_FALSE_COLOURS"),
            (O::GAMEOPTION_NO_CHANGING_WAR_PEACE, "TECH_CARD_FALSE_COLOURS"),
            (O::GAMEOPTION_NO_RELIGION_4, "TECH_CARD_HERALD_OF_AGARES"),
        ] {
            let wonder = d.t::<TechType>(name);
            assert!(all.contains(&wonder), "{name}");
            g.setup.options[option] = true;
            let expected: Vec<TechType> = all.iter().copied().filter(|&t| t != wonder).collect();
            assert_eq!(pool(&g), expected, "{name}");
            g.setup.options[option] = false;
        }
    }

    /// A barbarian True Wonder stronghold founded and staffed by hand (band 1).
    fn found_stronghold(g: &mut Game) -> CityId {
        let d = g.d;
        let barbarian = g.barbarian_player();
        let plot = g
            .map
            .plot_ids()
            .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && g.player_can_found(barbarian, g.map.xy(t).0, g.map.xy(t).1, false))
            .expect("a free land plot");
        let (x, y) = g.map.xy(plot);
        let wonder = d.techs.keys().find(|&t| is_true_wonder(d, t) && wonder_band(d, t) == 1 && !g.wonder_placed(t)).expect("a free wonder");
        g.found_wonder_stronghold(x, y, wonder, 1).expect("founded")
    }

    /// Gives player `p` the plot's culture by far, within its culture range.
    fn culture_to(g: &mut Game, plot: PlotIdx, p: PlayerId) {
        let level = g.d.culture_levels.keys().next().unwrap();
        g.map.plots[plot].culture_range_cities[p][level] += 1;
        g.map.plots[plot].culture[p] = 1_000_000;
        assert_eq!(g.plot_calculate_cultural_owner(plot), Some(p));
    }

    #[test]
    fn city_is_stronghold_only_while_barbarian_and_holding_a_wonder() {
        let mut g = game();
        let plain = found_barbarian_city(&mut g);
        assert!(!g.city_is_stronghold(plain));
        let c = found_stronghold(&mut g);
        assert!(g.city_is_stronghold(c));
        let plot = g.city_plot(c);
        g.player_acquire_city(PlayerId(0), c, true, false, true);
        let c0 = g.map.plots[plot].plot_city.unwrap();
        assert!(g.cities[c0].wonder.is_some());
        assert!(!g.city_is_stronghold(c0), "a civilization's wonder city is no stronghold");
    }

    /// Change from FFH2: a stronghold never revolts from culture (its garrison stays, no
    /// occupation), while a plain barbarian city in the same situation flips.
    #[test]
    fn stronghold_never_revolts_but_a_plain_barbarian_city_flips() {
        let mut g = game();
        let barbarian = g.barbarian_player();
        let p0 = PlayerId(0);

        let c = found_stronghold(&mut g);
        let plot = g.city_plot(c);
        let wonder = g.cities[c].wonder;
        let garrison: Vec<UnitId> = g.map.plots[plot].units.clone();
        assert!(!garrison.is_empty());
        culture_to(&mut g, plot, p0);
        for _ in 0..500 {
            g.plot_do_culture(plot);
        }
        let now = g.map.plots[plot].plot_city.expect("still a city");
        assert_eq!(g.cities[now].owner, barbarian, "the stronghold is still the barbarians'");
        assert_eq!(g.cities[now].wonder, wonder);
        for &u in &garrison {
            assert!(g.units.contains(u) && g.unit_plot(u) == plot, "the garrison stays in the city");
        }
        assert_eq!(g.cities[now].occupation_timer, 0);

        let plain = found_barbarian_city(&mut g);
        let plot = g.city_plot(plain);
        culture_to(&mut g, plot, p0);
        for _ in 0..500 {
            g.plot_do_culture(plot);
            if g.map.plots[plot].plot_city.is_some_and(|x| g.cities[x].owner == p0) {
                break;
            }
        }
        let now = g.map.plots[plot].plot_city.expect("still a city");
        assert_eq!(g.cities[now].owner, p0, "a plain barbarian city flips to the culture's owner");
    }

    /// A Rantine of player 0 (at peace with the barbarians, as the Clan of Embers is) in
    /// barbarian city `c`, the barbarian units that out-rate him removed; casts Convert City and
    /// returns him.
    fn rantine_converts(g: &mut Game, c: CityId) -> UnitId {
        let d = g.d;
        let p0 = PlayerId(0);
        let t0 = g.players[p0].team;
        let barb_team = g.barbarian_team();
        g.teams[t0].barbarian_ally = true;
        if g.at_war(t0, barb_team) {
            g.team_make_peace(t0, barb_team, false);
        }
        let plot = g.city_plot(c);
        let (x, y) = g.map.xy(plot);
        let rantine = g.player_init_unit(p0, d.t::<UnitType>("UNIT_RANTINE"), x, y, None, None);
        for u in g.map.plots[plot].units.clone() {
            if g.units.contains(u) && g.units[u].owner != p0 && g.unit_rating(u) > g.unit_rating(rantine) {
                g.unit_kill(u, false, None);
            }
        }
        let spell = d.t::<SpellType>("SPELL_CONVERT_CITY_RANTINE");
        assert!(g.unit_can_cast(rantine, spell, false), "Rantine can convert the city: {:?}", g.unit_cast_refusal(rantine, spell, false));
        g.unit_cast(rantine, spell);
        let now = g.map.plots[plot].plot_city.expect("still a city");
        assert_eq!(g.cities[now].owner, p0, "the city is converted");
        rantine
    }

    /// Change from FFH2 (the owner's rule, 2026-12-19): converting a stronghold consumes Rantine;
    /// a plain barbarian city is converted as before and he lives.
    #[test]
    fn rantine_is_consumed_by_a_stronghold_but_not_by_a_plain_city() {
        let mut g = game();
        let t0 = g.players[PlayerId(0)].team;

        let c = found_stronghold(&mut g);
        let wonder = g.cities[c].wonder.unwrap();
        let rantine = rantine_converts(&mut g, c);
        assert!(g.teams[t0].has_tech[wonder], "his team holds the wonder's tech");
        assert!(!g.units.contains(rantine) || g.units[rantine].death_delay, "Rantine is consumed");

        let plain = found_barbarian_city(&mut g);
        let rantine = rantine_converts(&mut g, plain);
        assert!(g.units.contains(rantine) && !g.units[rantine].death_delay, "Rantine lives");
    }

    /// Hyborem's Whisper does not take a stronghold.
    #[test]
    fn ashen_veil_pick_skips_strongholds() {
        let mut g = game();
        let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        let c = found_stronghold(&mut g);
        g.cities[c].has_religion[veil] = true;
        assert!(!g.city_is_capital(c));
        assert_eq!(g.cf_get_ashen_veil_city(1), None);
        let plain = found_barbarian_city(&mut g);
        g.cities[plain].has_religion[veil] = true;
        assert!(!g.city_is_capital(plain));
        assert_eq!(g.cf_get_ashen_veil_city(1), Some(plain));
    }

    #[test]
    fn wonder_national_building_is_pre_built_in_stronghold_and_survives_capture() {
        let mut g = game();
        let d = g.d;
        let barbarian = g.barbarian_player();
        let p0 = PlayerId(0);
        let t0 = g.players[p0].team;
        let sky = d.t::<TechType>("TECH_CARD_SECOND_SKY");
        let sky_bldg = wonder_building(d, sky).expect("The Second Sky has a National Wonder building");
        assert_eq!(sky_bldg, d.t::<BuildingType>("BUILDING_SECOND_SKY"));

        let plot = g
            .map
            .plot_ids()
            .find(|&t| g.map.plots[t].improvement_type.is_none() && g.player_can_found(barbarian, g.map.xy(t).0, g.map.xy(t).1, false))
            .expect("land");
        let (x, y) = g.map.xy(plot);
        let barb_city = g.found_wonder_stronghold(x, y, sky, 1).expect("founded");
        assert_eq!(g.city_num_building(barb_city, sky_bldg), 1, "pre-built in stronghold");

        // The conqueror is not told he loses it (the entity audit, F570).
        let losses = g.player_conquest_keep_losses(p0, barb_city);
        assert!(!losses.never_capture.contains(&sky_bldg));
        assert!(losses.at_risk.iter().all(|&(b, _)| b != sky_bldg));

        // Capturing the stronghold preserves BUILDING_SECOND_SKY (despite never_capture: true),
        // blocks constructing a second copy elsewhere, and reveals all sites to the conqueror.
        g.player_acquire_city(p0, barb_city, true, false, true);
        let c0 = g.map.plots[plot].plot_city.unwrap();
        assert_eq!(g.city_num_building(c0, sky_bldg), 1, "wonder building survives capture");
        assert!(!g.player_can_construct(p0, sky_bldg, false, false, false), "cannot construct a duplicate");
        let any_site = g.map.plot_ids().find(|&q| crate::ffh::cards::world_spells_2::is_site(&g, q));
        if let Some(site) = any_site {
            assert!(g.map.plots[site].revealed[t0], "capturing The Second Sky reveals sites");
        }
    }

    /// Barbarian strongholds housing empire-wide or periodic Wonder buildings do not grant those
    /// benefits to the barbarians, and Maponos's Cradle starts its 20-turn timer on capture.
    #[test]
    fn barbarian_strongholds_do_not_activate_empire_wonder_buildings() {
        let mut g = game();
        let d = g.d;
        let barbarian = g.barbarian_player();
        let p0 = PlayerId(0);

        let free_plot = |g: &Game| {
            g.map
                .plot_ids()
                .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && g.player_can_found(barbarian, g.map.xy(t).0, g.map.xy(t).1, false))
                .expect("a free land plot")
        };

        for (wonder_name, band) in [
            ("TECH_CARD_WALL_OF_THE_KINGS", 2),
            ("TECH_CARD_PRIZE_COURTS", 2),
            ("TECH_CARD_HALL_OF_JUDGMENT", 2),
            ("TECH_CARD_MAPONOS_CRADLE", 1),
        ] {
            let w = d.t::<TechType>(wonder_name);
            if !g.wonder_placed(w) {
                let plot = free_plot(&g);
                let (x, y) = g.map.xy(plot);
                g.found_wonder_stronghold(x, y, w, band).expect("founded");
            }
        }

        assert!(!g.player_border_stops_enemies(barbarian), "Wall of the Kings inactive for barbarians");
        assert_eq!(g.player_naval_capture_percent(barbarian), 0, "Prize Courts inactive for barbarians");
        assert!(!g.player_conquest_keeps_all(barbarian), "Hall of Judgment inactive for barbarians");

        let cradle_tech = d.t::<TechType>("TECH_CARD_MAPONOS_CRADLE");
        let cradle_bldg = d.t::<BuildingType>("BUILDING_MAPONOS_CRADLE");
        let cradle_city = g.cities.iter().find_map(|(id, c)| (c.wonder == Some(cradle_tech)).then_some(id)).unwrap();
        let cradle_plot = g.city_plot(cradle_city);
        let barb_units_before = g.players[barbarian].units.len();
        g.set_game_turn(20);
        g.city_do_free_units(cradle_city);
        assert_eq!(g.players[barbarian].units.len(), barb_units_before, "Maponos's Cradle spawns no barbarian units");

        // Capturing Maponos's Cradle on turn 19 resets its timer to turn 19 (not firing on turn 20).
        g.set_game_turn(19);
        g.player_acquire_city(p0, cradle_city, true, false, true);
        let c0 = g.map.plots[cradle_plot].plot_city.unwrap();
        assert_eq!(g.cities[c0].building_original_time[cradle_bldg], 19);
        let p0_units_before = g.players[p0].units.len();
        g.set_game_turn(20);
        g.city_do_free_units(c0);
        assert_eq!(g.players[p0].units.len(), p0_units_before, "timer starts from capture turn");
        g.set_game_turn(39);
        g.city_do_free_units(c0);
        assert_eq!(g.players[p0].units.len(), p0_units_before + 1, "fires 20 turns after capture");
    }

    /// Razing (including One City Challenge auto-raze) a stronghold does not grant its Wonder tech,
    /// spread its religion, or reveal map sites.
    #[test]
    fn auto_razing_a_stronghold_grants_no_wonder_effects() {
        let mut g = game();
        let d = g.d;
        let barbarian = g.barbarian_player();
        let p0 = PlayerId(0);
        let t0 = g.players[p0].team;
        g.players[p0].human = true;
        g.setup.options[GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE] = true;

        // Give p0 a home city so we can verify religion does not spread to it.
        let home_plot = g.player_get_starting_plot(p0).unwrap();
        let (hx, hy) = g.map.xy(home_plot);
        let home = g.player_init_city(p0, hx, hy, false, true);

        let free_plot = |g: &Game| {
            g.map
                .plot_ids()
                .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && g.player_can_found(barbarian, g.map.xy(t).0, g.map.xy(t).1, false))
                .expect("a free land plot")
        };

        // Case 1: Faith wonder (Junil's Hall of Mercy -> The Order).
        let hall = d.t::<TechType>("TECH_CARD_HALL_OF_JUDGMENT");
        let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
        let existing_hall = g.cities.iter().find_map(|(id, c)| (c.wonder == Some(hall)).then_some(id));
        let hall_city = existing_hall.unwrap_or_else(|| {
            let plot = free_plot(&g);
            let (x, y) = g.map.xy(plot);
            g.found_wonder_stronghold(x, y, hall, 2).expect("founded")
        });
        g.log.enabled = true;
        g.log.entries.clear();
        g.player_acquire_city(p0, hall_city, true, false, true);
        assert!(!g.teams[t0].has_tech[hall], "razed stronghold grants no tech");
        assert!(!g.cities[home].has_religion[order], "razed stronghold spreads no religion");
        assert!(!g.log.entries.iter().any(|e| e.text.contains("Wonder gained")), "no spurious gain log: {:?}", g.log.entries);

        // Case 2: Dome of the Second Sky (reveals sites).
        let sky = d.t::<TechType>("TECH_CARD_SECOND_SKY");
        let existing_sky = g.cities.iter().find_map(|(id, c)| (c.wonder == Some(sky)).then_some(id));
        let sky_city = existing_sky.unwrap_or_else(|| {
            let plot = free_plot(&g);
            let (x, y) = g.map.xy(plot);
            g.found_wonder_stronghold(x, y, sky, 1).expect("founded")
        });
        let hidden_site = g
            .map
            .plot_ids()
            .find(|&q| crate::ffh::cards::world_spells_2::is_site(&g, q) && !g.map.plots[q].revealed[t0]);
        g.player_acquire_city(p0, sky_city, true, false, true);
        assert!(!g.teams[t0].has_tech[sky], "razed Second Sky grants no tech");
        if let Some(site) = hidden_site {
            assert!(!g.map.plots[site].revealed[t0], "razed Second Sky reveals no sites");
        }
    }

    /// Fallback placement relaxes band 2 (9 -> 8) and band 3 (11 -> 8) start distance rather than
    /// keeping it at 9/11 via `.max(8)`.
    #[test]
    fn placement_fallback_relaxes_start_distance_for_band_2_and_3() {
        let mut g = game();
        let d = g.d;
        let barbarian = g.barbarian_player();
        let starts: Vec<PlotIdx> = g.civ_player_ids().filter(|&p| g.players[p].alive).filter_map(|p| g.player_get_starting_plot(p)).collect();
        // Disable founding everywhere except plots whose nearest start distance is exactly 8.
        let mut allowed_at_8 = 0;
        for p in g.map.plot_ids() {
            let (x, y) = g.map.xy(p);
            let nearest = starts.iter().map(|&s| g.plot_distance(x, y, g.map.xy(s).0, g.map.xy(s).1)).min().unwrap_or(99);
            if nearest != 8 {
                g.map.plots[p].found_disabled = true;
            } else if !g.plot_is_water(p)
                && !g.plot_is_impassable(p)
                && !g.plot_is_city(p, false, None)
                && g.map.plots[p].improvement_type.is_none()
                && !g.map.plots[p].found_disabled
                && g.player_ai_found_value(barbarian, x, y, d.defines.min_barbarian_city_starting_distance, false, &[]) > 0
            {
                allowed_at_8 += 1;
            }
        }
        if allowed_at_8 > 0 {
            assert!(g.find_wonder_stronghold_plot(2).is_some(), "band 2 fallback accepts distance 8");
            assert!(g.find_wonder_stronghold_plot(3).is_some(), "band 3 fallback accepts distance 8");
        }
    }
}
