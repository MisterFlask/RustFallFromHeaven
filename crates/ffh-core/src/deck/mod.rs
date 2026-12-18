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
                    self.log.msg_marked(turn, target, pos, LogMark::City, LogTag::None, || format!("True Wonder claimed: {wname} ({city_name})!"));
                } else {
                    self.log.msg(turn, target, || format!("True Wonder claimed: {wname} ({city_name})!"));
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
                    self.log.msg_marked(turn, target, pos, LogMark::City, LogTag::None, || format!("True Wonder lost: {wname} ({city_name})."));
                } else {
                    self.log.msg(turn, target, || format!("True Wonder lost: {wname} ({city_name})."));
                }
            }
        }
    }

    /// Places fully-staffed barbarian strongholds housing True Wonders across the map during
    /// `set_initial_items` (skipped under `GAMEOPTION_NO_BARBARIANS`).
    pub fn place_wonder_strongholds(&mut self) {
        if self.is_option(GameOptionType::GAMEOPTION_NO_BARBARIANS) {
            return;
        }
        let d = self.d;
        let barbarian = self.barbarian_player();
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
                let pool: Vec<TechType> = d.techs.keys().filter(|&t| is_true_wonder(d, t) && wonder_band(d, t) == band && !self.wonder_placed(t)).collect();
                if pool.is_empty() {
                    break;
                }
                let Some(plot) = self.find_wonder_stronghold_plot(band) else {
                    break;
                };
                let pick = self.soren_rand_num(pool.len() as i32, "Wonder Stronghold Pick") as usize;
                let wonder = pool[pick];
                let (x, y) = self.map.xy(plot);
                self.player_found(barbarian, x, y);
                if let Some(c) = self.map.plots[plot].plot_city {
                    self.cities[c].wonder = Some(wonder);
                    self.staff_wonder_stronghold(c, band);
                }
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
            .or_else(|| self.find_wonder_stronghold_plot_with(band, min_start.max(8), 4))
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

            // Enforce minimum distance from every civ's starting plot.
            let mut nearest_start = i32::MAX;
            let mut too_close = false;
            for &s in &starts {
                let (sx, sy) = self.map.xy(s);
                let dist = self.plot_distance(x, y, sx, sy);
                if dist < min_start_dist {
                    too_close = true;
                    break;
                }
                nearest_start = nearest_start.min(dist);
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
            // Band 1/2 favour contested mid-ground; Band 3 favours remote wilderness.
            if nearest_start < i32::MAX {
                value += match band {
                    1 => (14 - (nearest_start - 8).abs()).max(0) * 15,
                    2 => (16 - (nearest_start - 11).abs()).max(0) * 15,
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

        let (pop, buildings, defenders, promos): (i32, &[&str], &[(&str, usize)], &[&str]) = match band {
            1 => (
                2,
                &["BUILDING_PALISADE"],
                &[("UNIT_WARRIOR", 2), ("UNIT_ARCHER", 1)],
                &["PROMOTION_CITY_GARRISON1"],
            ),
            2 => (
                4,
                &["BUILDING_WALLS"],
                &[("UNIT_AXEMAN", 2), ("UNIT_ARCHER", 2), ("UNIT_ADEPT", 1)],
                &["PROMOTION_COMBAT1", "PROMOTION_CITY_GARRISON1"],
            ),
            _ => (
                6,
                &["BUILDING_WALLS", "BUILDING_MAGE_GUILD"],
                &[("UNIT_CHAMPION", 2), ("UNIT_HILL_GIANT", 1), ("UNIT_LONGBOWMAN", 2), ("UNIT_MAGE", 1)],
                &["PROMOTION_COMBAT2", "PROMOTION_CITY_GARRISON2"],
            ),
        };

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
        assert_eq!(wonders.len(), 54, "expected 54 curated True Wonders, got {}", wonders.len());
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
        assert!(is_true_wonder(d, d.t::<TechType>("TECH_CARD_MAGOCRACY")));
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

    #[test]
    fn capturing_wonder_city_grants_and_losing_it_revokes_including_civics() {
        let mut g = game();
        let d = g.d;
        let magocracy = d.t::<TechType>("TECH_CARD_MAGOCRACY");
        let civic = d.t::<CivicType>("CIVIC_MAGOCRACY");
        let gov = d.civics[civic].civic_option_type.unwrap();
        let barbarian = g.barbarian_player();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let t0 = g.players[p0].team;
        let t1 = g.players[p1].team;

        // Place a fresh barbarian stronghold with Magocracy.
        let plot = g
            .map
            .plot_ids()
            .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && !g.plot_is_city(t, false, None))
            .expect("land");
        let (x, y) = g.map.xy(plot);
        g.player_found(barbarian, x, y);
        let barb_city = g.map.plots[plot].plot_city.unwrap();
        g.city_set_population(barb_city, 2);
        g.cities[barb_city].wonder = Some(magocracy);
        assert!(!g.teams[t0].has_tech[magocracy]);

        // Player 0 captures it: gains Magocracy and can adopt its civic.
        g.player_acquire_city(p0, barb_city, true, false, true);
        let c0 = g.map.plots[plot].plot_city.unwrap();
        g.city_set_population(c0, 2);
        assert_eq!(g.cities[c0].wonder, Some(magocracy));
        assert!(g.teams[t0].has_tech[magocracy]);
        g.player_set_civics(p0, gov, Some(civic));
        assert_eq!(g.players[p0].civics[gov], Some(civic));

        // Player 1 captures it from Player 0: Player 0 loses Magocracy + its civic, Player 1 gains it.
        g.player_acquire_city(p1, c0, true, false, true);
        let c1 = g.map.plots[plot].plot_city.unwrap();
        assert_eq!(g.cities[c1].wonder, Some(magocracy));
        assert!(!g.teams[t0].has_tech[magocracy]);
        assert_ne!(g.players[p0].civics[gov], Some(civic), "lost wonder reverts its civic");
        assert!(g.teams[t1].has_tech[magocracy]);

        // Razing the city removes the wonder from Player 1 too.
        g.city_kill(c1, true);
        assert!(!g.teams[t1].has_tech[magocracy]);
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
            .find(|&t| !g.plot_is_water(t) && !g.plot_is_impassable(t) && !g.plot_is_city(t, false, None))
            .expect("land");
        let (x, y) = g.map.xy(plot);
        g.player_found(barbarian, x, y);
        let barb_city = g.map.plots[plot].plot_city.unwrap();
        g.cities[barb_city].wonder = Some(sky);
        g.staff_wonder_stronghold(barb_city, 1);
        assert_eq!(g.city_num_building(barb_city, sky_bldg), 1, "pre-built in stronghold");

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
}
