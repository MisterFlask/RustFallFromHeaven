//! CvPlayer: economy -- gold (unit cost/supply, maintenance, civic upkeep is in
//! `civics_religion.rs`, inflation), commerce percents and rates, research (rate, queue,
//! per-turn progress), golden ages, yields, happiness/health modifiers, specialists, and
//! the "update every city" helpers.
//!
//! CvGameUtils hooks reached from here: `cannotResearch` (USE_CANNOT_RESEARCH_CALLBACK, on in
//! FFH2) is `py_cannot_research`. The others never change the C++ result in FFH2, so they are
//! not called: `isPlayerResearch` (returns True) and `canResearch` (returns False) are also
//! disabled by their USE_*_CALLBACK defines; `getExtraCost` returns 0; `doGold`, `doResearch`
//! and `skipResearchPopup` return False (= run the C++ default).


use crate::controller::AiHook;
use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// The tech-specific parts of a player's research modifier on a tech
/// (`Game::player_research_modifier_parts`), in percent.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ResearchModifierParts {
    /// Added to 100: the civilizations met that know the tech (up to
    /// `TECH_COST_TOTAL_KNOWN_TEAM_MODIFIER`, by their share of all civilizations).
    pub known_by_others: i32,
    /// Added to 100: `TECH_COST_KNOWN_PREREQ_MODIFIER` for each alternative prerequisite known.
    pub known_prereqs: i32,
    /// A held unique feature's bonus on the tech (multiplies).
    pub feature: i32,
    /// Inspiration's bonus on the tech (multiplies; `player/inspiration.rs`).
    pub inspired: i32,
    /// The modifier: `(100 + known_by_others + known_prereqs)`, times `(100 + feature)` and
    /// `(100 + inspired)` percent.
    pub total: i32,
}

/// Out-parameters of C++ `CvPlayer::calculateUnitCost(int& iFreeUnits, ...)`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitCostBreakdown {
    pub free_units: i32,
    pub free_military_units: i32,
    pub paid_units: i32,
    pub paid_military_units: i32,
    /// Ordinary upkeep only (docs/EMPIRE.md). The limit, charges actually covered and gold
    /// saved after difficulty scaling, before inflation. Independent of the soldiers' curve.
    pub soldier_support_limit: i32,
    pub supported_soldiers: i32,
    pub soldier_support_saved: i32,
    pub base_unit_cost: i32,
    pub military_cost: i32,
    pub extra_cost: i32,
    /// This game's soldiers' upkeep curve (docs/MUSTER.md, section 4): its gold before the
    /// handicap's percents (`Game::player_soldier_curve_cost`).
    pub soldier_cost: i32,
    /// The C++ return value.
    pub cost: i32,
}

/// Out-parameters of C++ `CvPlayer::calculateUnitSupply(int& iPaidUnits, int& iBaseSupplyCost)`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitSupplyBreakdown {
    pub paid_units: i32,
    pub base_supply_cost: i32,
    /// The C++ return value.
    pub supply: i32,
}

/// Why a player can never research a tech (`Game::player_ever_research_refusal`), a check of
/// C++ `CvPlayer::canEverResearch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EverResearchRefusal {
    /// The tech is disabled in the data.
    Disabled,
    /// This civilization does not research it.
    Civilization(CivilizationType),
    /// It requires this state religion.
    StateReligion(ReligionType),
    /// The rules' Python `cannotResearch` (a religion switched off by a game option, an agnostic
    /// leader's religion tech, Seafaring for any civilization but the Lanun).
    Script,
}

impl Game {
    /// C++ `GC.getHandicapInfo(getHandicapType())`: the player's own difficulty. Every player
    /// slot has one (C++ would index the table with -1 for NO_HANDICAP).
    fn player_handicap_info(&self, p: PlayerId) -> &'static HandicapInfo {
        let d = self.d;
        let handicap = self.player_get_handicap_type(p).expect("player without a handicap");
        &d.handicaps[handicap]
    }

    // ------------------------------------------------------------------ "update every city" helpers

    /// C++ `CvPlayer::updateYield`.
    pub fn player_update_yield(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_yield(c);
        }
    }

    /// C++ `CvPlayer::updateMaintenance`.
    pub fn player_update_maintenance(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_maintenance(c);
        }
    }

    /// C++ `CvPlayer::updatePowerHealth`.
    pub fn player_update_power_health(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_power_health(c);
        }
    }

    /// C++ `CvPlayer::updateExtraBuildingHappiness`.
    pub fn player_update_extra_building_happiness(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_extra_building_happiness(c);
        }
    }

    /// C++ `CvPlayer::updateExtraBuildingHealth`.
    pub fn player_update_extra_building_health(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_extra_building_health(c);
        }
    }

    /// C++ `CvPlayer::updateFeatureHappiness`.
    pub fn player_update_feature_happiness(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_feature_happiness(c);
        }
    }

    /// C++ `CvPlayer::updateReligionHappiness`.
    pub fn player_update_religion_happiness(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_religion_happiness(c);
        }
    }

    /// C++ `CvPlayer::updateExtraSpecialistYield`.
    pub fn player_update_extra_specialist_yield(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_extra_specialist_yields(c);
        }
    }

    /// C++ `CvPlayer::updateCommerce(eCommerce)`.
    pub fn player_update_commerce_type(&mut self, p: PlayerId, commerce: CommerceType) {
        for c in self.players[p].cities.clone() {
            self.city_update_commerce(c, commerce);
        }
    }

    /// C++ `CvPlayer::updateCommerce()`.
    pub fn player_update_commerce(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_commerces(c);
        }
    }

    /// C++ `CvPlayer::updateBuildingCommerce`.
    pub fn player_update_building_commerce(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_building_commerce(c);
        }
    }

    /// C++ `CvPlayer::updateReligionCommerce`.
    pub fn player_update_religion_commerce(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_religion_commerces(c);
        }
    }

    /// C++ `CvPlayer::updateCorporation`.
    pub fn player_update_corporation(&mut self, p: PlayerId) {
        for c in self.players[p].cities.clone() {
            self.city_update_corporation(c);
        }
    }

    /// C++ `CvPlayer::updateCitySight(bIncrement, bUpdatePlotGroups)`: applies/removes the
    /// sight of every city's own plot.
    pub fn player_update_city_sight(&mut self, p: PlayerId, increment: bool, update_plot_groups: bool) {
        for c in self.players[p].cities.clone() {
            let plot = self.city_plot(c);
            self.plot_update_sight(plot, increment, update_plot_groups);
        }
    }

    // ------------------------------------------------------------------ totals over cities

    /// C++ `CvPlayer::calculateTotalYield(eYield)`.
    pub fn player_calculate_total_yield(&self, p: PlayerId, yield_type: YieldType) -> i32 {
        let mut total = 0;
        for &c in &self.players[p].cities {
            total += self.city_yield_rate(c, yield_type);
        }
        total
    }

    // ------------------------------------------------------------------ gold: costs and income

    /// C++ `CvPlayer::calculateUnitCost(int& iFreeUnits, ...)`: unit support cost with its
    /// breakdown (FFH: units with a duration are free).
    pub fn player_calculate_unit_cost_breakdown(&self, p: PlayerId) -> UnitCostBreakdown {
        let per_city = self.players[p].civics.iter().flatten().map(|&c| self.d.civics[c].soldier_support_per_city).sum();
        self.player_unit_cost_with_soldier_support(p, per_city)
    }

    /// Also used to price a proposed civic against the same units and existing exemptions.
    pub fn player_unit_cost_with_soldier_support(&self, p: PlayerId, per_city: i32) -> UnitCostBreakdown {
        let d = self.d;
        let pl = &self.players[p];
        let handicap = self.player_handicap_info(p);

        let mut free_units = handicap.free_units;

        free_units += pl.base_free_units;
        free_units += (pl.total_population * pl.free_units_population_percent) / 100;

        //FfH: Added by Kael 06/20/2010
        for &u in &pl.units {
            // (This game's trade, docs/TRADE.md 3.2: a Caravan costs no upkeep either; nor does a
            // city guard, docs/SIEGES.md, or a unit without upkeep, docs/MUSTER.md.)
            if self.units[u].duration > 0 || self.unit_is_caravan(u) || self.unit_is_city_guard(u) || self.unit_has_no_upkeep(u) {
                free_units += 1;
            }
        }
        //FfH: End Add

        let mut free_military_units = pl.base_free_military_units;
        free_military_units += (pl.total_population * pl.free_military_units_population_percent) / 100;

        if !pl.human && self.team_has_met_human(pl.team) {
            free_units += pl.num_cities(); // XXX
            free_military_units += pl.num_cities(); // XXX
        }

        // A city supports soldiers anywhere, including garrisons and commissioned troops.
        // The exemption can't cover more charges than soldiers, or pay out unused slots.
        let soldier_support_limit = if per_city > 0 { per_city * self.player_num_real_cities(p) } else { 0 };
        let (supported_soldiers, soldier_cost) = if soldier_support_limit > 0 {
            // Below the allowance we can stop at the last supported soldier. For larger
            // armies one tally supplies both the raw soldier count and the separate curve.
            let (slots, curve) = if pl.units.len() as i32 <= d.defines.soldier_allowance {
                let n = pl.units.iter().filter(|&&u| self.unit_is_army_unit(u) && !self.unit_has_no_upkeep(u)).take(soldier_support_limit as usize).count();
                (n as i32, 0)
            } else {
                let tally = self.player_soldier_tally(p);
                (soldier_support_limit.min(tally.soldiers), tally.cost)
            };
            let covered = slots.min((pl.num_units() - free_units).max(0));
            free_units += slots;
            (covered, curve)
        } else {
            (0, self.player_soldier_curve_cost(p))
        };
        let paid_units = 0.max(pl.num_units() - free_units);
        let paid_military_units = 0.max(pl.num_military_units - free_military_units);

        let base_unit_cost = paid_units * pl.gold_per_unit;
        let military_cost = paid_military_units * pl.gold_per_military_unit;
        let extra_cost = pl.extra_unit_cost;
        // Sum the costs before scaling. Rounding each charge separately would misprice the
        // saving on difficulties that pay a fraction of unit upkeep.
        let free = self.player_army_is_free(p);
        let scaled = |raw: i32| {
            if free {
                return 0;
            }
            let mut cost = raw * handicap.unit_cost_percent / 100;
            if !pl.human && !self.player_is_barbarian(p) {
                cost = cost * d.handicaps[self.handicap].ai_unit_cost_percent / 100;
            }
            debug_assert!(cost >= 0);
            cost.max(0)
        };
        let raw = military_cost + base_unit_cost + extra_cost + soldier_cost;
        let cost = scaled(raw);
        let soldier_support_saved = if supported_soldiers > 0 { scaled(raw + supported_soldiers * pl.gold_per_unit) - cost } else { 0 };

        UnitCostBreakdown {
            free_units,
            free_military_units,
            paid_units,
            paid_military_units,
            soldier_support_limit,
            supported_soldiers,
            soldier_support_saved,
            base_unit_cost,
            military_cost,
            extra_cost,
            soldier_cost,
            cost,
        }
    }

    /// C++ `CvPlayer::calculateUnitCost()` (0 in anarchy or with FFH disabled production).
    pub fn player_calculate_unit_cost(&self, p: PlayerId) -> i32 {
        if self.player_is_anarchy(p) {
            return 0;
        }

        //FfH: Added by Kael 10/03/2008
        if self.players[p].disable_production > 0 {
            return 0;
        }
        //FfH: End Add

        self.player_calculate_unit_cost_breakdown(p).cost
    }

    /// C++ `CvPlayer::calculateUnitSupply()` (0 in anarchy or with FFH disabled production).
    pub fn player_calculate_unit_supply(&self, p: PlayerId) -> i32 {
        if self.player_is_anarchy(p) {
            return 0;
        }

        //FfH: Added by Kael 10/03/2008
        if self.players[p].disable_production > 0 {
            return 0;
        }
        //FfH: End Add

        self.player_calculate_unit_supply_breakdown(p).supply
    }

    /// C++ `CvPlayer::calculateUnitSupply(int& iPaidUnits, int& iBaseSupplyCost)`. A unit without
    /// upkeep costs no supply either (`UnitInfo::no_upkeep`).
    pub fn player_calculate_unit_supply_breakdown(&self, p: PlayerId) -> UnitSupplyBreakdown {
        let d = self.d;

        let team = self.players[p].team;
        let free = self.players[p].units.iter().filter(|&&u| self.unit_has_no_upkeep(u) && self.units[u].duration == 0 && self.plot_is_outside_borders_of(self.unit_plot(u), team)).count() as i32;
        let paid_units = 0.max(self.players[p].num_outside_units - free - d.defines.initial_free_outside_units);

        let mut base_supply_cost = paid_units * d.defines.initial_outside_unit_gold_percent;
        base_supply_cost /= 100;

        let mut supply = base_supply_cost;

        if !self.players[p].human && !self.player_is_barbarian(p) {
            supply *= d.handicaps[self.handicap].ai_unit_supply_percent;
            supply /= 100;

        }
        if self.player_army_is_free(p) {
            supply = 0;
        }

        debug_assert!(supply >= 0);

        UnitSupplyBreakdown { paid_units, base_supply_cost, supply }
    }

    /// C++ `CvPlayer::calculatePreInflatedCosts` (units + supply + maintenance + civic upkeep
    /// + Python `getExtraCost`).
    pub fn player_calculate_pre_inflated_costs(&self, p: PlayerId) -> i32 {
        // Not in C++: a crusade Host costs no one anything (docs/CRUSADE.md).
        if self.player_is_crusade_host(p) {
            return 0;
        }

        // Python getExtraCost(ePlayer): FFH2's CvGameUtils returns 0.
        let extra_cost = 0;

        self.player_calculate_unit_cost(p)
            + self.player_calculate_unit_supply(p)
            + self.player_get_total_maintenance(p)
            + extra_cost
    }

    /// C++ `CvPlayer::calculateInflationRate`.
    pub fn player_calculate_inflation_rate(&self, p: PlayerId) -> i32 {
        let d = self.d;
        let speed = &d.game_speeds[self.game_speed_type()];

        let mut turns = (self.game_turn() + self.elapsed_game_turns) / 2;

        if self.max_turns() > 0 {
            turns = self.max_turns().min(turns);
        }

        turns += speed.inflation_offset;

        if turns <= 0 {
            return 0;
        }

        let mut inflation_per_turn_times10000 = speed.inflation_percent;
        inflation_per_turn_times10000 *= self.player_handicap_info(p).inflation_percent;
        inflation_per_turn_times10000 /= 100;

        let mut modifier = self.players[p].inflation_modifier;
        if !self.players[p].human && !self.player_is_barbarian(p) {
            let ai_modifier = d.handicaps[self.handicap].ai_inflation_percent;
            modifier += ai_modifier - 100;
        }

        inflation_per_turn_times10000 *= 0.max(100 + modifier);
        inflation_per_turn_times10000 /= 100;

        // Keep up to second order terms in binomial series
        let mut rate_percent = (turns * inflation_per_turn_times10000) / 100;
        // C++ quirk: the 32-bit product (evaluated left to right) can overflow late in long
        // games; MSVC wraps it.
        rate_percent += turns
            .wrapping_mul(turns - 1)
            .wrapping_mul(inflation_per_turn_times10000)
            .wrapping_mul(inflation_per_turn_times10000)
            / 2000000;

        // C++: FAssert(iRatePercent >= 0) -- debug-only, and the wrapped product can break it.
        rate_percent
    }

    /// C++ `CvPlayer::calculateInflatedCosts`.
    pub fn player_calculate_inflated_costs(&self, p: PlayerId) -> i32 {
        let mut costs = self.player_calculate_pre_inflated_costs(p);

        costs *= 0.max(self.player_calculate_inflation_rate(p) + 100);
        costs /= 100;

        costs
    }

    /// C++ `CvPlayer::calculateBaseNetGold`.
    pub fn player_calculate_base_net_gold(&self, p: PlayerId) -> i32 {
        let mut net_gold = self.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD) + self.players[p].gold_per_turn;
        net_gold -= self.player_calculate_inflated_costs(p);
        net_gold
    }

    /// C++ `CvPlayer::calculateGoldRate`.
    pub fn player_calculate_gold_rate(&self, p: PlayerId) -> i32 {
        if self.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH) {
            self.player_calculate_base_net_gold(p)
        } else {
            0.min(self.player_calculate_base_net_research(p, None) + self.player_calculate_base_net_gold(p))
        }
    }

    /// C++ `CvPlayer::calculateTotalCommerce`.
    pub fn player_calculate_total_commerce(&self, p: PlayerId) -> i32 {
        let mut total = self.player_calculate_base_net_gold(p) + self.player_calculate_base_net_research(p, None);
        for i in 0..CommerceType::NUM {
            let c = CommerceType::from_usize(i);
            if c != CommerceType::COMMERCE_GOLD && c != CommerceType::COMMERCE_RESEARCH {
                total += self.player_get_commerce_rate(p, c);
            }
        }
        total
    }

    /// C++ `CvPlayer::doGold` (Python `doGold` override; gold strike and unit disbanding).
    pub fn player_do_gold(&mut self, p: PlayerId) {
        // Python doGold(ePlayer): FFH2's CvGameUtils returns False, so the C++ default runs.

        let gold_change = self.player_calculate_gold_rate(p);

        // C++: FAssert(isHuman() || isBarbarian() || ((getGold() + iGoldChange) >= 0) || isAnarchy())
        // -- debug-only, and it fails whenever even a 100% gold rate cannot pay the costs.

        // changeGold(iGoldChange)
        self.players[p].gold += gold_change;

        let mut strike = false;

        if self.players[p].gold < 0 {
            // setGold(0)
            self.players[p].gold = 0;

            if !self.player_is_barbarian(p) && self.players[p].num_cities() > 0 {
                strike = true;
            }
        }

        if strike {
            // setStrike(true): the "units on strike" message is shown only to the active player (UI).
            self.players[p].strike = true;
            // changeStrikeTurns(1)
            self.players[p].strike_turns += 1;

            if self.players[p].strike_turns > 1 {
                let disband_unit = self.players[p].strike_turns / 2; // XXX mod?

                for _ in 0..disband_unit {
                    self.player_disband_unit(p, true);

                    if self.player_calculate_gold_rate(p) >= 0 {
                        break;
                    }
                }
            }
        } else {
            // setStrike(false)
            self.players[p].strike = false;
        }
    }

    /// C++ `CvPlayer::verifyGoldCommercePercent`: raises the gold rate until the treasury
    /// does not go negative.
    pub fn player_verify_gold_commerce_percent(&mut self, p: PlayerId) {
        while self.players[p].gold + self.player_calculate_gold_rate(p) < 0 {
            let step = self.d.defines.commerce_percent_change_increments;
            self.player_change_commerce_percent(p, CommerceType::COMMERCE_GOLD, step);

            if self.players[p].commerce_percent[CommerceType::COMMERCE_GOLD.idx()] == 100 {
                break;
            }
        }
    }

    /// C++ `CvPlayer::getTotalMaintenance` (the member is stored x100).
    pub fn player_get_total_maintenance(&self, p: PlayerId) -> i32 {
        self.players[p].total_maintenance / 100
    }

    /// C++ `CvPlayer::changeDistanceMaintenanceModifier`.
    pub fn player_change_distance_maintenance_modifier(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].distance_maintenance_modifier += change;
            self.player_update_maintenance(p);
        }
    }

    /// C++ `CvPlayer::changeNumCitiesMaintenanceModifier`.
    pub fn player_change_num_cities_maintenance_modifier(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].num_cities_maintenance_modifier += change;
            self.player_update_maintenance(p);
        }
    }

    /// C++ `CvPlayer::changeCorporationMaintenanceModifier`.
    pub fn player_change_corporation_maintenance_modifier(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].corporation_maintenance_modifier += change;
            self.player_update_maintenance(p);
        }
    }

    /// C++ `CvPlayer::changeGoldPerTurnByPlayer`: gold-per-turn deal payments.
    pub fn player_change_gold_per_turn_by_player(&mut self, p: PlayerId, other: PlayerId, change: i32) {
        if change != 0 {
            let pl = &mut self.players[p];
            pl.gold_per_turn += change;
            pl.gold_per_turn_by_player[other] += change;

            if !pl.human {
                // AI: AI_doCommerce() (re-balances the commerce sliders)
                self.ai_hook(p, AiHook::DoCommerce(p));
            }
        }
    }

    // ------------------------------------------------------------------ commerce

    /// C++ `CvPlayer::setCommercePercent`: clamps to 0..100 and re-balances the other
    /// commerce percents so they total 100.
    pub fn player_set_commerce_percent(&mut self, p: PlayerId, commerce: CommerceType, new_value: i32) {
        let ci = commerce.idx();
        let old_value = self.players[p].commerce_percent[ci];
        // C++ range(iNewValue, 0, 100)
        self.players[p].commerce_percent[ci] = new_value.max(0).min(100);

        if old_value != self.players[p].commerce_percent[ci] {
            let percents = &mut self.players[p].commerce_percent;
            let mut total: i32 = percents.iter().sum();

            for i in 0..CommerceType::NUM {
                if i != ci {
                    if total != 100 {
                        let adjustment = percents[i].min(total - 100);
                        percents[i] -= adjustment;
                        total -= adjustment;
                    } else {
                        break;
                    }
                }
            }

            debug_assert_eq!(total, 100);

            self.player_update_commerce(p);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeCommercePercent`.
    pub fn player_change_commerce_percent(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        let new_value = self.players[p].commerce_percent[commerce.idx()] + change;
        self.player_set_commerce_percent(p, commerce, new_value);
    }

    /// C++ `CvPlayer::getCommerceRate(eIndex)`: the x100 member divided by 100; the espionage
    /// slot counts as culture (there is no espionage); 0 while FFH research is disabled.
    pub fn player_get_commerce_rate(&self, p: PlayerId, commerce: CommerceType) -> i32 {
        let pl = &self.players[p];

        let mut rate = pl.commerce_rate[commerce.idx()];
        if commerce == CommerceType::COMMERCE_CULTURE {
            rate += pl.commerce_rate[CommerceType::COMMERCE_ESPIONAGE.idx()];
        } else if commerce == CommerceType::COMMERCE_ESPIONAGE {
            rate = 0;
        }

        //FfH: Added by Kael 08/28/2008 (every commerce type, not only research, reads 0)
        if pl.disable_research > 0 {
            return 0;
        }
        //FfH: End Add

        // Vassal commerce tribute (docs/VASSALS.md, section 6): 10% under Economy/Steady, 0%
        // under Mobilize, added to the master at empire level split by the master's sliders.
        if commerce == CommerceType::COMMERCE_GOLD || commerce == CommerceType::COMMERCE_RESEARCH {
            rate -= self.player_vassal_tribute_out_x100(p, commerce);
            rate += self.player_vassal_tribute_in_x100(p, commerce);
        }

        rate / 100
    }

    /// C++ `CvPlayer::changeCommerceRateModifier`.
    pub fn player_change_commerce_rate_modifier(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].commerce_rate_modifier[commerce.idx()] += change;
            self.player_update_commerce_type(p, commerce);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeCapitalCommerceRateModifier`.
    pub fn player_change_capital_commerce_rate_modifier(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].capital_commerce_rate_modifier[commerce.idx()] += change;

            if let Some(capital_city) = self.player_get_capital_city(p) {
                self.city_update_commerces(capital_city);

                // AI_setAssignWorkDirty(true)
                self.cities[capital_city].ai_assign_work_dirty = true;
            }
        }
    }

    /// C++ `CvPlayer::changeFreeCityCommerce`.
    pub fn player_change_free_city_commerce(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].free_city_commerce[commerce.idx()] += change;
            debug_assert!(self.players[p].free_city_commerce[commerce.idx()] >= 0);
            self.player_update_commerce_type(p, commerce);
        }
    }

    /// C++ `CvPlayer::changeStateReligionBuildingCommerce`.
    pub fn player_change_state_religion_building_commerce(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].state_religion_building_commerce[commerce.idx()] += change;
            self.player_update_commerce_type(p, commerce);
        }
    }

    /// C++ `CvPlayer::changeSpecialistExtraCommerce`.
    pub fn player_change_specialist_extra_commerce(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].specialist_extra_commerce[commerce.idx()] += change;
            self.player_update_commerce_type(p, commerce);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeSpecialistTypeExtraCommerce` (FFH).
    pub fn player_change_specialist_type_extra_commerce(&mut self, p: PlayerId, specialist: SpecialistType, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].specialist_type_extra_commerce[specialist][commerce.idx()] += change;
            self.player_update_commerce(p);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::isCommerceFlexible(eIndex)`.
    pub fn player_is_commerce_flexible(&self, p: PlayerId, commerce: CommerceType) -> bool {
        let pl = &self.players[p];

        if !pl.founded_first_city {
            return false;
        }

        // There is no espionage.
        if commerce == CommerceType::COMMERCE_ESPIONAGE {
            return false;
        }

        self.d.commerces[commerce].flexible_percent
            || pl.commerce_flexible_count[commerce.idx()] > 0
            || self.team_is_commerce_flexible(pl.team, commerce)
    }

    /// C++ `CvPlayer::changeCommerceFlexibleCount`.
    pub fn player_change_commerce_flexible_count(&mut self, p: PlayerId, commerce: CommerceType, change: i32) {
        if change != 0 {
            self.players[p].commerce_flexible_count[commerce.idx()] += change;

            if !self.player_is_commerce_flexible(p, commerce) {
                self.player_set_commerce_percent(p, commerce, 0);
            }
        }
    }

    /// C++ `CvPlayer::specialistCommerce(eSpecialist, eCommerce)` (FFH adds the
    /// per-specialist-type extra commerce).
    pub fn player_specialist_commerce(&self, p: PlayerId, specialist: SpecialistType, commerce: CommerceType) -> i32 {
        let ci = commerce.idx();
        let pl = &self.players[p];

        //FfH: Modified by Kael 11/08/2007
        self.d.specialists[specialist].commerce_change[ci] + pl.specialist_extra_commerce[ci] + pl.specialist_type_extra_commerce[specialist][ci]
        //FfH: End Modify
    }

    // ------------------------------------------------------------------ research

    /// C++ `CvPlayer::chooseTech(iDiscover, szText, bFront)`: in C++ a tech-chooser popup
    /// for humans (`iDiscover` free techs); route the choice through the controller.
    ///
    /// The popup (`CvDLLButtonPopup::launchChooseTechPopup`) lists the techs `canResearch`
    /// accepts; a research choice (`iDiscover == 0`) is cancelled while the player already
    /// researches something or the game is over (`OnFocus`). The pick runs as `CvNetResearch`
    /// (CvMessageData.cpp): a free tech is granted (`setHasTech`) and the popup reopens for
    /// the remaining free techs; a research pick replaces the queue (`pushResearch(eTech, true)`).
    /// `szText` (popup header) and `bFront` (popup order) are UI only.
    ///
    /// The popup goes through `CvPlayer::addPopup`, which deletes it for a non-human player, so
    /// for AI players the call does nothing (e.g. `CvTeam::setHasTech`'s "research next" popup
    /// or the Iron Orb event's free tech).
    pub fn player_choose_tech(&mut self, p: PlayerId, discover: i32) {
        // `CvPlayer::addPopup` deletes popups for non-human players, so for an AI player this
        // does nothing (e.g. Python `chooseTech(1, ..)` in the Iron Orb event grants no tech).
        if !self.players[p].human {
            return;
        }
        // Python skipResearchPopup(ePlayer): FFH2's CvGameUtils returns False.
        let team = self.players[p].team;

        if discover > 0 {
            // AI_chooseFreeTech's decision for humans: the controller picks a free tech.
            let Some(tech) = self.controller(p).choose_free_tech(self, p) else {
                return;
            };
            if !self.player_can_research(p, tech) {
                return;
            }

            // CvNetResearch::Execute (m_iDiscover > 0)
            self.team_set_has_tech(team, tech, true, Some(p), true, true);

            if discover > 1 {
                // C++ reopens the popup for the active player, who made this choice.
                self.player_choose_tech(p, discover - 1);
            }
        } else {
            // OnFocus: the research popup is cancelled while research is set or the game is over.
            if self.player_get_current_research(p).is_some() || self.player_is_dominion(p) || self.game_state == GameStateType::GAMESTATE_OVER {
                return;
            }

            let Some(tech) = self.controller(p).choose_research(self, p) else {
                return;
            };

            // CvNetResearch::Execute (m_iDiscover == 0, no shift key: replace the queue)
            if self.player_can_ever_research(p, tech) {
                if self.team_is_has_tech(team, Some(tech)) || self.players[p].researching_tech[tech] {
                    self.player_clear_research_queue(p);
                }
                self.player_push_research(p, tech, true);
            }
        }
    }

    /// C++ `CvPlayer::calculateResearchModifier(eTech)` (100 for NO_TECH): the percent the
    /// player's research rate counts on `tech` (`player_research_modifier_parts`).
    pub fn player_calculate_research_modifier(&self, p: PlayerId, tech: Option<TechType>) -> i32 {
        match tech {
            Some(tech) => self.player_research_modifier_parts(p, tech).total,
            None => 100,
        }
    }

    /// The tech-specific parts of the research modifier of `p` on `tech`, and their total (C++
    /// `calculateResearchModifier`, which they are): the share of the civilizations it met that
    /// know the tech (`TECH_COST_TOTAL_KNOWN_TEAM_MODIFIER`), the alternative prerequisites it
    /// knows (`TECH_COST_KNOWN_PREREQ_MODIFIER` each), both added to 100; then, not in FFH2, a held
    /// unique feature's and Inspiration's bonuses, each multiplying the whole.
    pub fn player_research_modifier_parts(&self, p: PlayerId, tech: TechType) -> ResearchModifierParts {
        let d = self.d;
        let p = self.player_tech_root(p);
        let team = self.players[p].team;

        let mut known_count = 0;
        let mut possible_known_count = 0;

        for t in self.civ_team_ids() {
            // (Not a crusade's Host: it is no civilization, and it knows no technology. Nor a
            // Dominion, whose techs are its master's.)
            if self.team_is_alive(t) && !self.team_is_crusade_host(t) && self.team_tech_root(t) == t {
                if self.teams[team].has_met[t] && self.team_is_has_tech(t, Some(tech)) {
                    known_count += 1;
                }

                possible_known_count += 1;
            }
        }

        let known_by_others = if possible_known_count > 0 { (d.defines.tech_cost_total_known_team_modifier * known_count) / possible_known_count } else { 0 };

        let mut possible_paths = 0;
        let mut unknown_paths = 0;

        for &prereq in &d.techs[tech].prereq_or_techs {
            if !self.team_is_has_tech(team, Some(prereq)) {
                unknown_paths += 1;
            }

            possible_paths += 1;
        }

        debug_assert!(possible_paths >= unknown_paths, "The number of possible paths is expected to match or exceed the number of unknown ones");

        let known_prereqs = (possible_paths - unknown_paths) * d.defines.tech_cost_known_prereq_modifier;

        let mut total = 100 + known_by_others + known_prereqs;

        // Not in FFH2: a unique feature inside the team's borders and Inspiration each multiply
        // research on their techs.
        let feature = self.team_tech_research_bonus_percent(team, tech);
        let inspired = self.player_inspiration_percent(p, tech);
        let bonus = self.player_tech_research_bonus_percent(p, tech);
        if bonus > 0 {
            total = total * (100 + bonus) / 100;
        }

        ResearchModifierParts { known_by_others, known_prereqs, feature, inspired, total }
    }

    /// C++ `CvPlayer::calculateBaseNetResearch(eTech = NO_TECH)` (NO_TECH = current research).
    pub fn player_calculate_base_net_research(&self, p: PlayerId, tech: Option<TechType>) -> i32 {
        let research_tech = if tech.is_some() { tech } else { self.player_get_current_research(p) };
        ((self.d.defines.base_research_rate + self.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH))
            * self.player_calculate_research_modifier(p, research_tech))
            / 100
    }

    /// C++ `CvPlayer::calculateResearchRate(eTech = NO_TECH)`, and not in C++ what the player's
    /// Dominions add (`crate::dominion`).
    pub fn player_calculate_research_rate(&self, p: PlayerId, tech: Option<TechType>) -> i32 {
        self.player_dominions_research(p, tech) + self.player_calculate_own_research_rate(p, tech)
    }

    /// [`Self::player_calculate_research_rate`] without the Dominions' part.
    fn player_calculate_own_research_rate(&self, p: PlayerId, tech: Option<TechType>) -> i32 {
        if self.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH) {
            self.player_calculate_base_net_research(p, tech)
        } else {
            1.max(self.player_calculate_base_net_research(p, tech) + self.player_calculate_base_net_gold(p))
        }
    }

    /// C++ `CvPlayer::isResearch` (Python `isPlayerResearch`; requires a founded first city).
    pub fn player_is_research(&self, p: PlayerId) -> bool {
        // Python isPlayerResearch(ePlayer) only with USE_IS_PLAYER_RESEARCH_CALLBACK (0 in FFH2);
        // FFH2's CvGameUtils returns True anyway, which never vetoes.

        if !self.players[p].founded_first_city {
            return false;
        }

        true
    }

    /// C++ `CvPlayer::canEverResearch(eTech)`.
    pub fn player_can_ever_research(&self, p: PlayerId, tech: TechType) -> bool {
        self.player_ever_research_refusal(p, tech).is_none()
    }

    /// Why player `p` can never research `tech` ([`Self::player_can_ever_research`]): the first
    /// check that fails; `None` when it can.
    pub fn player_ever_research_refusal(&self, p: PlayerId, tech: TechType) -> Option<EverResearchRefusal> {
        let d = self.d;
        // (A Dominion's tree is its master's.)
        let p = self.player_tech_root(p);

        if d.techs[tech].disable {
            return Some(EverResearchRefusal::Disabled);
        }

        let civ = self.player_get_civilization_type(p).expect("player without a civilization");
        if d.civilizations[civ].civilization_disable_techs[tech] {
            return Some(EverResearchRefusal::Civilization(civ));
        }

        //FfH Techs: Added by Kael 08/09/2007
        if let Some(prereq_religion) = d.techs[tech].prereq_religion {
            if self.player_get_state_religion(p) != Some(prereq_religion) {
                return Some(EverResearchRefusal::StateReligion(prereq_religion));
            }
        }
        //FfH: End Add

        if d.defines.use_cannot_research_callback != 0 {
            // Python cannotResearch(ePlayer, eTech, False)
            if self.py_cannot_research(p, tech, false) {
                return Some(EverResearchRefusal::Script);
            }
        }

        None
    }

    /// C++ `CvPlayer::canResearch(eTech)` (its `bTrade`, for technology trading, is gone: technology
    /// is in no deal, docs/PORTING.md "Changes from FFH2").
    pub fn player_can_research(&self, p: PlayerId, tech: TechType) -> bool {
        // Python canResearch(ePlayer, eTech, bTrade) only with USE_CAN_RESEARCH_CALLBACK (0 in
        // FFH2); FFH2's CvGameUtils returns False anyway (= no override).

        let d = self.d;
        let p = self.player_tech_root(p);

        if !self.player_is_research(p) {
            return false;
        }

        let team = self.players[p].team;

        if self.team_is_has_tech(team, Some(tech)) {
            return false;
        }

        let mut found_possible = false;
        let mut found_valid = false;

        for &prereq in &d.techs[tech].prereq_or_techs {
            found_possible = true;

            if self.team_is_has_tech(team, Some(prereq)) {
                found_valid = true;
                break;
            }
        }

        if found_possible && !found_valid {
            return false;
        }

        for &prereq in &d.techs[tech].prereq_and_techs {
            if !self.team_is_has_tech(team, Some(prereq)) {
                return false;
            }
        }

        if !self.player_can_ever_research(p, tech) {
            return false;
        }

        true
    }

    /// C++ `CvPlayer::getCurrentResearch` (head of the research queue; a Dominion's is its master's).
    pub fn player_get_current_research(&self, p: PlayerId) -> Option<TechType> {
        self.players[self.player_tech_root(p)].research_queue.first().copied()
    }

    /// C++ `CvPlayer::isCurrentResearchRepeat`.
    pub fn player_is_current_research_repeat(&self, p: PlayerId) -> bool {
        match self.player_get_current_research(p) {
            Some(current_research) => self.d.techs[current_research].repeat,
            None => false,
        }
    }

    /// C++ `CvPlayer::isNoResearchAvailable`.
    pub fn player_is_no_research_available(&self, p: PlayerId) -> bool {
        if self.player_get_current_research(p).is_some() {
            return false;
        }

        for tech in self.d.techs.keys() {
            if self.player_can_research(p, tech) {
                return false;
            }
        }

        true
    }

    /// C++ `CvPlayer::getResearchTurnsLeft(eTech, bOverflow)`.
    pub fn player_get_research_turns_left(&self, p: PlayerId, tech: TechType, overflow: bool) -> i32 {
        let turns_left = self.player_get_research_turns_left_times100(p, tech, overflow);
        // C++ quirk: MAX_INT + 99 overflows (to a negative value, clamped to 1 below).
        let turns_left = turns_left.wrapping_add(99) / 100; // round up
        1.max(turns_left)
    }

    /// C++ `CvPlayer::getResearchTurnsLeftTimes100(eTech, bOverflow)` (MAX_INT if no research).
    pub fn player_get_research_turns_left_times100(&self, p: PlayerId, tech: TechType, overflow: bool) -> i32 {
        let p = self.player_tech_root(p);
        let team = self.players[p].team;

        let mut research_rate = 0;
        let mut overflow_research = 0;

        for other in self.player_ids() {
            if self.players[other].alive && self.players[other].team == team && (other == p || self.player_get_current_research(other) == Some(tech)) {
                research_rate += self.player_calculate_research_rate(other, Some(tech));
                // C++: the modifier is this player's (`calculateResearchModifier(eTech)`).
                overflow_research += (self.players[other].overflow_research * self.player_calculate_research_modifier(p, Some(tech))) / 100;
            }
        }

        if research_rate == 0 {
            return i32::MAX;
        }

        let mut research_left = self.team_get_research_left(team, tech);

        if overflow {
            research_left -= overflow_research;
        }

        research_left *= 100;

        let mut turns_left = research_left / research_rate;

        if turns_left * research_rate < research_left {
            turns_left += 1;
        }

        1.max(turns_left)
    }

    /// C++ `CvPlayer::findPathLength(eTech, bCost = true)`: research cost (or number of
    /// techs) still needed for `tech`, through its AND prerequisites and the cheapest OR one.
    pub fn player_find_path_length(&self, p: PlayerId, tech: TechType, cost: bool) -> i32 {
        let d = self.d;
        let team = self.players[p].team;

        if self.team_is_has_tech(team, Some(tech)) || self.players[p].researching_tech[tech] {
            // We have this tech, no reason to add this to the pre-reqs
            // Base case return 0, we know it...
            return 0;
        }

        let mut path_length = 0;

        // Cycle through the and paths and add up their tech lengths
        for &prereq in &d.techs[tech].prereq_and_techs {
            path_length += self.player_find_path_length(p, prereq, cost);
        }

        let mut shortest_or: Option<TechType> = None;
        let mut shortest_path = i32::MAX;
        // Find the shortest OR tech
        for &prereq in &d.techs[tech].prereq_or_techs {
            // Recursively find the path length (takes into account all ANDs)
            let num_steps = self.player_find_path_length(p, prereq, cost);

            // If the prereq is a valid tech and its the current shortest, mark it as such
            if num_steps < shortest_path {
                shortest_or = Some(prereq);
                shortest_path = num_steps;
            }
        }

        // If the shortest OR is a valid tech, add the steps to it...
        if shortest_or.is_some() {
            path_length += shortest_path;
        }

        path_length + if cost { self.team_get_research_cost(team, tech) } else { 1 }
    }

    /// C++ `CvPlayer::getQueuePosition(eTech)`: 1-based position in the research queue, -1 if absent.
    pub fn player_get_queue_position(&self, p: PlayerId, tech: TechType) -> i32 {
        match self.players[p].research_queue.iter().position(|&t| t == tech) {
            Some(i) => i as i32 + 1,
            None => -1,
        }
    }

    /// C++ `CvPlayer::clearResearchQueue`.
    pub fn player_clear_research_queue(&mut self, p: PlayerId) {
        let pl = &mut self.players[p];
        pl.research_queue.clear();
        pl.researching_tech.fill(false);
    }

    /// C++ `CvPlayer::pushResearch(eTech, bClear = false)`: queues `tech` and its missing
    /// prerequisites (shortest OR path); Python `techSelected` event.
    pub fn player_push_research(&mut self, p: PlayerId, tech: TechType, clear: bool) -> bool {
        let d = self.d;
        let team = self.players[p].team;

        // (A Dominion has no queue of its own: `crate::dominion`.)
        if self.player_is_dominion(p) {
            return false;
        }

        if self.team_is_has_tech(team, Some(tech)) || self.players[p].researching_tech[tech] {
            // We have this tech, no reason to add this to the pre-reqs
            return true;
        }

        if !self.player_can_ever_research(p, tech) {
            return false;
        }

        // Pop the entire queue...
        if clear {
            self.player_clear_research_queue(p);
        }

        // Add in all the pre-reqs for the and techs...
        for &prereq in &d.techs[tech].prereq_and_techs {
            if !self.player_push_research(p, prereq, false) {
                return false;
            }
        }

        // Will return the shortest path of all the or techs.  Tie breaker goes to the first one...
        let mut shortest_or: Option<TechType> = None;
        let mut shortest_path = i32::MAX;
        let mut or_prereq_found = false;
        // Cycle through all the OR techs
        for &prereq in &d.techs[tech].prereq_or_techs {
            or_prereq_found = true;

            // If the pre-req exists, and we have it, it is the shortest path, get out, we're done
            if self.team_is_has_tech(team, Some(prereq)) {
                shortest_or = Some(prereq);
                break;
            }

            if self.player_can_ever_research(p, prereq) {
                // Find the length of the path to this pre-req
                let num_steps = self.player_find_path_length(p, prereq, true);

                // If this pre-req is a valid tech, and its the shortest current path, set it as such
                if num_steps < shortest_path {
                    shortest_or = Some(prereq);
                    shortest_path = num_steps;
                }
            }
        }

        // If the shortest path tech is valid, push it (and its children) on to the research queue recursively
        if let Some(shortest_or) = shortest_or {
            if !self.player_push_research(p, shortest_or, false) {
                return false;
            }
        } else if or_prereq_found {
            return false;
        }

        // Insert this tech at the end of the queue
        self.players[p].research_queue.push(tech);

        // setResearchingTech(eTech, true)
        self.players[p].researching_tech[tech] = true;

        // (dirty bits for the active team: UI)

        // ONEVENT - Tech selected (any)
        self.ev_tech_selected(tech, p);

        true
    }

    /// C++ `CvPlayer::popResearch(eTech)`.
    pub fn player_pop_research(&mut self, p: PlayerId, tech: TechType) {
        let pl = &mut self.players[p];
        if let Some(i) = pl.research_queue.iter().position(|&t| t == tech) {
            pl.research_queue.remove(i);
        }
        pl.researching_tech[tech] = false;
    }

    /// C++ `CvPlayer::doResearch` (Python `doResearch` override; research choice through
    /// the controller, overflow, team research progress).
    pub fn player_do_research(&mut self, p: PlayerId) {
        // Python doResearch(ePlayer): FFH2's CvGameUtils returns False, so the C++ default runs.

        // (A Dominion's research is part of its master's rate: `player_dominions_research`.)
        if self.player_is_research(p) && !self.player_is_dominion(p) {
            let mut force_research_choice = false;

            if self.player_get_current_research(p).is_none() {
                if self.active_player == Some(p) {
                    self.player_choose_tech(p, 0);
                }

                if self.elapsed_game_turns > 4 {
                    // AI_chooseResearch() (for every player, humans included, with no popup):
                    // the controller's `ai_choose_research` decides and its tech is pushed (C++
                    // `pushResearch(eBestTech)`).
                    // AI: AI_chooseResearch also returns early while getDisableResearch() > 0,
                    // clears the (empty) queue and first tries a teammate's current research
                    // and Python AI_chooseTech -- choice policy, left to the controller.
                    // AI_chooseResearch returns at once while research is disabled (FfH Stasis,
                    // CvPlayerAI.cpp:5241), keeping the stored research for later.
                    if self.players[p].disable_research == 0 {
                        if let Some(tech) = self.controller(p).ai_choose_research(self, p) {
                            self.player_push_research(p, tech, false);
                        }
                    }

                    force_research_choice = true;
                }
            }

            let current_tech = self.player_get_current_research(p);
            match current_tech {
                None => {
                    let overflow = (100 * self.player_calculate_research_rate(p, None))
                        / 1.max(self.player_calculate_research_modifier(p, current_tech));
                    // changeOverflowResearch(iOverflow)
                    self.players[p].overflow_research += overflow;
                }
                Some(current_tech) => {
                    let overflow_research =
                        (self.players[p].overflow_research * self.player_calculate_research_modifier(p, Some(current_tech))) / 100;
                    // setOverflowResearch(0)
                    self.players[p].overflow_research = 0;
                    let team = self.players[p].team;
                    let change = self.player_calculate_research_rate(p, None) + overflow_research;
                    self.team_change_research_progress(team, current_tech, change, p);
                }
            }

            if force_research_choice {
                self.player_clear_research_queue(p);
            }
        }
    }

    /// C++ `CvPlayer::getTechFreeUnit(eTech)`.
    pub fn player_get_tech_free_unit(&self, p: PlayerId, tech: TechType) -> Option<UnitType> {
        let d = self.d;

        let unit_class = d.techs[tech].first_free_unit_class?;

        let civ = self.player_get_civilization_type(p).expect("player without a civilization");
        let unit = d.civ_unit(civ, unit_class)?;

        if d.units[unit].espionage_points > 0 {
            return None;
        }

        Some(unit)
    }

    /// C++ `CvPlayer::isHasTech(iTech)` (FFH shortcut for the team's `isHasTech`).
    pub fn player_is_has_tech(&self, p: PlayerId, tech: TechType) -> bool {
        self.team_is_has_tech(self.players[p].team, Some(tech))
    }

    // ------------------------------------------------------------------ golden age

    /// C++ `CvPlayer::isGoldenAge`.
    pub fn player_is_golden_age(&self, p: PlayerId) -> bool {
        self.players[p].golden_age_turns > 0
    }

    /// C++ `CvPlayer::changeGoldenAgeTurns`: ends anarchy when a golden age starts, updates
    /// yields, Python golden age events.
    pub fn player_change_golden_age_turns(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            let old_golden_age = self.player_is_golden_age(p);

            self.players[p].golden_age_turns += change;
            debug_assert!(self.players[p].golden_age_turns >= 0);

            if old_golden_age != self.player_is_golden_age(p) {
                if self.player_is_golden_age(p) {
                    let anarchy_turns = self.players[p].anarchy_turns;
                    self.player_change_anarchy_turns(p, -anarchy_turns);
                }

                self.player_update_yield(p);

                if self.player_is_golden_age(p) {
                    // Replay message TXT_KEY_MISC_PLAYER_GOLDEN_AGE_BEGINS (replay: not ported).
                    let turn = self.game_turn();
                    let name = self.player_get_name(p);
                    self.log.msg(turn, Some(p), || format!("{name} begins a golden age"));

                    self.ev_golden_age(p);
                } else {
                    self.ev_end_golden_age(p);
                }

                // (TXT_KEY_MISC_PLAYER_GOLDEN_AGE_HAS_BEGUN / _ENDED messages to every alive player
                // that has met this team: UI.)
            }
        }
    }

    /// This game's (the Exile trait, `TraitInfo::capital_golden_age_civilizations`): the
    /// civilization whose golden age player `p` would gain by conquering city `c` now. `None`: `c` is
    /// no capital, `p` has no such trait for its owner's civilization, or has had that golden age.
    pub fn player_capital_golden_age(&self, p: PlayerId, c: CityId) -> Option<CivilizationType> {
        let owner = self.cities[c].owner;
        // (A crusade's Host has a civilization type but is none.)
        if owner == p || !self.city_is_capital(c) || self.player_is_crusade_host(owner) {
            return None;
        }
        let civ = self.player_get_civilization_type(owner)?;
        let named = self.d.traits.keys().any(|t| self.players[p].traits[t] && self.d.traits[t].capital_golden_age_civilizations[civ]);
        (named && !self.players[p].capitals_claimed.0.contains(&civ)).then_some(civ)
    }

    /// Player `p` has conquered the capital of `civ` ([`Self::player_capital_golden_age`]): its golden
    /// age, added to one under way.
    pub(crate) fn player_claim_capital(&mut self, p: PlayerId, civ: CivilizationType) {
        self.players[p].capitals_claimed.0.push(civ);
        let turns = self.player_get_golden_age_length(p);
        let turn = self.game_turn();
        let d = self.d;
        self.log.msg(turn, Some(p), || format!("Exile: {turns} turns of Golden Age for capturing the {} capital", d.text.name(&d.civilizations[civ].adjective_key)));
        self.player_change_golden_age_turns(p, turns);
    }

    /// C++ `CvPlayer::getGoldenAgeLength`.
    pub fn player_get_golden_age_length(&self, p: PlayerId) -> i32 {
        (self.golden_age_length() * 0.max(100 + self.players[p].golden_age_modifier)) / 100
    }

    // ------------------------------------------------------------------ yields

    /// C++ `CvPlayer::changeSeaPlotYield`.
    pub fn player_change_sea_plot_yield(&mut self, p: PlayerId, yield_type: YieldType, change: i32) {
        if change != 0 {
            self.players[p].sea_plot_yield[yield_type.idx()] += change;
            self.player_update_yield(p);
        }
    }

    /// C++ `CvPlayer::changeYieldRateModifier`.
    pub fn player_change_yield_rate_modifier(&mut self, p: PlayerId, yield_type: YieldType, change: i32) {
        if change != 0 {
            self.players[p].yield_rate_modifier[yield_type.idx()] += change;


            if yield_type == YieldType::YIELD_COMMERCE {
                self.player_update_commerce(p);
            }

            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeCapitalYieldRateModifier`.
    pub fn player_change_capital_yield_rate_modifier(&mut self, p: PlayerId, yield_type: YieldType, change: i32) {
        if change != 0 {
            self.players[p].capital_yield_rate_modifier[yield_type.idx()] += change;


            if let Some(capital_city) = self.player_get_capital_city(p) {
                if yield_type == YieldType::YIELD_COMMERCE {
                    self.city_update_commerces(capital_city);
                }

                // AI_setAssignWorkDirty(true)
                self.cities[capital_city].ai_assign_work_dirty = true;

                // (setInfoDirty for the active team: UI)
            }
        }
    }

    /// C++ `CvPlayer::updateExtraYieldThreshold(eIndex)` (best trait threshold).
    pub fn player_update_extra_yield_threshold(&mut self, p: PlayerId, yield_type: YieldType) {
        let d = self.d;
        let yi = yield_type.idx();

        let mut best_value = 0;

        for t in d.traits.keys() {
            if self.players[p].traits[t] {
                let threshold = d.traits[t].extra_yield_threshold[yi];
                if threshold > 0 && (best_value == 0 || threshold < best_value) {
                    best_value = threshold;
                }
            }
        }

        if self.players[p].extra_yield_threshold[yi] != best_value {
            self.players[p].extra_yield_threshold[yi] = best_value;
            debug_assert!(self.players[p].extra_yield_threshold[yi] >= 0);

            self.player_update_yield(p);
        }
    }

    /// C++ `CvPlayer::changeTradeYieldModifier`.
    pub fn player_change_trade_yield_modifier(&mut self, p: PlayerId, yield_type: YieldType, change: i32) {
        if change != 0 {
            self.players[p].trade_yield_modifier[yield_type.idx()] += change;
            self.trade_refresh_pay();
        }
    }

    /// C++ `CvPlayer::changeImprovementYieldChange`.
    pub fn player_change_improvement_yield_change(&mut self, p: PlayerId, improvement: ImprovementType, yield_type: YieldType, change: i32) {
        if change != 0 {
            self.players[p].improvement_yield_change[improvement][yield_type.idx()] += change;
            self.player_update_yield(p);
        }
    }

    /// C++ `CvPlayer::changeTradeRoutes`.
    pub fn player_change_trade_routes(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].trade_routes += change;
            // (Trade, docs/TRADE.md 3.1: the limit is read when a route is established.)
        }
    }

    /// C++ `CvPlayer::changeCoastalTradeRoutes`.
    pub fn player_change_coastal_trade_routes(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].coastal_trade_routes += change;
        }
    }

    /// C++ `CvPlayer::isNoForeignTrade`.
    pub fn player_is_no_foreign_trade(&self, p: PlayerId) -> bool {
        self.players[p].no_foreign_trade_count > 0
    }

    /// C++ `CvPlayer::changeNoForeignTradeCount` (a route it closes closes at its owner's next
    /// turn start: docs/TRADE.md, 3.4).
    pub fn player_change_no_foreign_trade_count(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].no_foreign_trade_count += change;
            debug_assert!(self.players[p].no_foreign_trade_count >= 0);
        }
    }

    // ------------------------------------------------------------------ corporations

    /// C++ `CvPlayer::isNoCorporations`.
    pub fn player_is_no_corporations(&self, p: PlayerId) -> bool {
        self.players[p].no_corporations_count > 0
    }

    /// C++ `CvPlayer::changeNoCorporationsCount`.
    pub fn player_change_no_corporations_count(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].no_corporations_count += change;
            debug_assert!(self.players[p].no_corporations_count >= 0);
            self.player_update_corporation(p);
        }
    }

    /// C++ `CvPlayer::isNoForeignCorporations`.
    pub fn player_is_no_foreign_corporations(&self, p: PlayerId) -> bool {
        self.players[p].no_foreign_corporations_count > 0
    }

    /// C++ `CvPlayer::changeNoForeignCorporationsCount`.
    pub fn player_change_no_foreign_corporations_count(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].no_foreign_corporations_count += change;
            debug_assert!(self.players[p].no_foreign_corporations_count >= 0);
            self.player_update_corporation(p);
        }
    }

    // ------------------------------------------------------------------ happiness and health

    /// C++ `CvPlayer::changeExtraHealth`.
    pub fn player_change_extra_health(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].extra_health += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeBuildingGoodHealth`.
    pub fn player_change_building_good_health(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].building_good_health += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeBuildingBadHealth`.
    pub fn player_change_building_bad_health(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].building_bad_health += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeExtraHappiness`.
    pub fn player_change_extra_happiness(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].extra_happiness += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeBuildingHappiness`.
    pub fn player_change_building_happiness(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].building_happiness += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeLargestCityHappiness`.
    pub fn player_change_largest_city_happiness(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].largest_city_happiness += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeHappyPerMilitaryUnit`.
    pub fn player_change_happy_per_military_unit(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].happy_per_military_unit += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeFeatureHappiness`.
    pub fn player_change_feature_happiness(&mut self, p: PlayerId, feature: FeatureType, change: i32) {
        if change != 0 {
            self.players[p].feature_happiness[feature] += change;
            self.player_update_feature_happiness(p);
        }
    }

    /// C++ `CvPlayer::isNoUnhealthyPopulation`.
    pub fn player_is_no_unhealthy_population(&self, p: PlayerId) -> bool {
        self.players[p].no_unhealthy_population_count > 0
    }

    /// C++ `CvPlayer::changeNoUnhealthyPopulationCount`.
    pub fn player_change_no_unhealthy_population_count(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].no_unhealthy_population_count += change;
            debug_assert!(self.players[p].no_unhealthy_population_count >= 0);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::isBuildingOnlyHealthy`.
    pub fn player_is_building_only_healthy(&self, p: PlayerId) -> bool {
        self.players[p].building_only_healthy_count > 0
    }

    /// C++ `CvPlayer::changeBuildingOnlyHealthyCount`.
    pub fn player_change_building_only_healthy_count(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].building_only_healthy_count += change;
            debug_assert!(self.players[p].building_only_healthy_count >= 0);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::getWarWearinessPercentAnger`.
    pub fn player_get_war_weariness_percent_anger(&self, p: PlayerId) -> i32 {
        // Card: Stoicism (docs/CARDS.md): war weariness causes no unhappiness.
        if self.player_no_war_weariness(p) {
            return 0;
        }

        self.players[p].war_weariness_percent_anger
    }

    /// C++ `CvPlayer::updateWarWearinessPercentAnger`.
    pub fn player_update_war_weariness_percent_anger(&mut self, p: PlayerId) {
        let content = self.player_content_in_holy_wars(p);
        let new_war_weariness_percent_anger = self.player_calculate_war_weariness_percent_anger(p, content);

        // (C++ compares against the getter, which here reads 0 under Stoicism: a new value of 0
        // then never reset a stale member, which came back as anger when Stoicism ended.)
        if self.players[p].war_weariness_percent_anger != new_war_weariness_percent_anger {
            self.players[p].war_weariness_percent_anger = new_war_weariness_percent_anger;

            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// The unhappiness of war weariness in the cities of player `p`, as [`Player::war_weariness_percent_anger`]
    /// holds it: of every war, or, `content_in_holy_wars` (Theocracy), only of those against teams that
    /// do not follow another religion.
    ///
    /// [`Player::war_weariness_percent_anger`]: crate::player::Player::war_weariness_percent_anger
    pub fn player_calculate_war_weariness_percent_anger(&self, p: PlayerId, content_in_holy_wars: bool) -> i32 {
        let mut new_war_weariness_percent_anger = 0;

        if !self.player_is_barbarian(p) && !self.player_is_minor_civ(p) {
            let team = self.players[p].team;

            for t in self.civ_team_ids() {
                if self.team_is_alive(t) && !self.team_is_minor_civ(t) && self.teams[t].at_war[team] && !(content_in_holy_wars && self.player_faith_differs(p, t)) {
                    new_war_weariness_percent_anger +=
                        (self.teams[team].war_weariness[t] * 0.max(100 + self.teams[t].enemy_war_weariness_modifier)) / 10000;
                }
            }
        }

        self.player_get_modified_war_weariness_percent_anger(p, new_war_weariness_percent_anger)
    }

    /// C++ `CvPlayer::getModifiedWarWearinessPercentAnger(iWarWearinessPercentAnger)`.
    pub fn player_get_modified_war_weariness_percent_anger(&self, p: PlayerId, war_weariness_percent_anger: i32) -> i32 {
        let d = self.d;
        let mut anger = war_weariness_percent_anger;

        anger *= d.defines.base_war_weariness_multiplier;

        if self.is_option(GameOptionType::GAMEOPTION_ALWAYS_WAR) || self.is_option(GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE) {
            anger *= 0.max(d.defines.forced_war_war_weariness_modifier + 100);
            anger /= 100;
        }

        if self.is_game_multi_player() {
            anger *= 0.max(d.defines.multiplayer_war_weariness_modifier + 100);
            anger /= 100;
        }

        anger *= 0.max(d.worlds[self.setup.world_size].war_weariness_modifier + 100);
        anger /= 100;

        if !self.players[p].human && !self.player_is_barbarian(p) && !self.player_is_minor_civ(p) {
            anger *= d.handicaps[self.handicap].ai_war_weariness_percent;
            anger /= 100;

        }

        anger
    }

    /// C++ `CvPlayer::changeWarWearinessModifier`.
    pub fn player_change_war_weariness_modifier(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].war_weariness_modifier += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    // ------------------------------------------------------------------ specialists

    /// C++ `CvPlayer::changeFreeSpecialist`.
    pub fn player_change_free_specialist(&mut self, p: PlayerId, change: i32) {
        if change != 0 {
            self.players[p].free_specialist += change;
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::isSpecialistValid`.
    pub fn player_is_specialist_valid(&self, p: PlayerId, specialist: SpecialistType) -> bool {
        self.players[p].specialist_valid_count[specialist] > 0
    }

    /// C++ `CvPlayer::changeSpecialistValidCount`.
    pub fn player_change_specialist_valid_count(&mut self, p: PlayerId, specialist: SpecialistType, change: i32) {
        if change != 0 {
            self.players[p].specialist_valid_count[specialist] += change;
            debug_assert!(self.players[p].specialist_valid_count[specialist] >= 0);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::changeSpecialistExtraYield`.
    pub fn player_change_specialist_extra_yield(&mut self, p: PlayerId, specialist: SpecialistType, yield_type: YieldType, change: i32) {
        if change != 0 {
            self.players[p].specialist_extra_yield[specialist][yield_type.idx()] += change;
            self.player_update_extra_specialist_yield(p);
            self.player_ai_make_assign_work_dirty(p);
        }
    }

    /// C++ `CvPlayer::specialistYield(eSpecialist, eYield)`.
    pub fn player_specialist_yield(&self, p: PlayerId, specialist: SpecialistType, yield_type: YieldType) -> i32 {
        let yi = yield_type.idx();
        self.d.specialists[specialist].yield_change[yi] + self.players[p].specialist_extra_yield[specialist][yi]
    }

    // ------------------------------------------------------------------ growth

    /// The sum of `f` over the civics of player `p`.
    fn player_civic_sum(&self, p: PlayerId, f: impl Fn(&CivicInfo) -> i32) -> i32 {
        self.players[p].civics.iter().flatten().map(|&c| f(&self.d.civics[c])).sum()
    }

    /// The food the civics of player `p` give each of its cities (Mercantilism).
    pub fn player_civic_city_food(&self, p: PlayerId) -> i32 {
        self.player_civic_sum(p, |i| i.city_food)
    }

    /// The happiness the civics of player `p` give each of its cities (Mercantilism).
    pub fn player_civic_city_happiness(&self, p: PlayerId) -> i32 {
        self.player_civic_sum(p, |i| i.city_happiness)
    }

    /// The happiness the traits of player `p` give each of its cities while `religion` is its state religion
    /// (Corrupted).
    pub fn player_faith_happiness_of(&self, p: PlayerId, religion: ReligionType) -> i32 {
        self.d.traits.keys().filter(|&t| self.players[p].traits[t]).map(|t| self.d.traits[t].faith_happiness[religion]).sum()
    }

    /// [`Game::player_faith_happiness_of`] the state religion player `p` has.
    pub fn player_faith_happiness(&self, p: PlayerId) -> i32 {
        self.player_get_state_religion(p).map_or(0, |r| self.player_faith_happiness_of(p, r))
    }

    /// The slots the civics of player `p` give each of its cities for `specialist` (Mercantilism):
    /// none for the default specialist and the settled great people, which take no slot.
    pub fn player_civic_specialist_slots(&self, p: PlayerId, specialist: SpecialistType) -> i32 {
        if self.d.specialists[specialist].great_people_unit_class.is_none() {
            return 0;
        }
        self.player_civic_sum(p, |i| i.specialist_slots)
    }

    /// Yield `y` the civics of player `p` give a city for each of its buildings of class `class`
    /// (Guilds). A city holds it in its base yield (`city_process_building`, `player_process_civics`).
    pub fn player_civic_building_yield(&self, p: PlayerId, class: BuildingClassType, y: YieldType) -> i32 {
        self.player_civic_sum(p, |i| if i.guild_buildings.contains(&class) { i.guild_building_yield[y.idx()] } else { 0 })
    }

    /// Commerce `k` the civics of player `p` give a city for each of its buildings of class `class`
    /// (Guilds).
    pub fn player_civic_building_commerce(&self, p: PlayerId, class: BuildingClassType, k: CommerceType) -> i32 {
        self.player_civic_sum(p, |i| if i.guild_buildings.contains(&class) { i.guild_building_commerce[k.idx()] } else { 0 })
    }

    /// The percent the civics of player `p` change the production of a building by, a `wonder` or not
    /// (Conquest, Arete).
    pub fn player_civic_building_production(&self, p: PlayerId, wonder: bool) -> i32 {
        self.player_civic_sum(p, |i| i.building_production_modifier + if wonder { i.wonder_production_modifier } else { 0 })
    }

    /// The percent the civics of player `p` change the production of rituals by (Conquest, Arete).
    pub fn player_civic_ritual_production(&self, p: PlayerId) -> i32 {
        self.player_civic_sum(p, |i| i.ritual_production_modifier)
    }

    /// Research each worked tile with mana gives the cities of player `p` by its civics (Magocracy).
    pub fn player_mana_tile_research(&self, p: PlayerId) -> i32 {
        self.player_civic_sum(p, |i| i.mana_tile_research)
    }

    /// The specialists of type `s` the civics of player `p` give each of its cities (Liberty). A city
    /// holds them in `free_specialist_count` ([`Game::city_process_civic`]).
    pub fn player_civic_free_specialists(&self, p: PlayerId, s: SpecialistType) -> i32 {
        self.player_civic_sum(p, |i| i.free_specialists.iter().filter(|&&(t, _)| t == s).map(|&(_, n)| n).sum())
    }

    /// Commerce `k` each luxury gives a city of player `p` by its civics (Consumption).
    pub fn player_civic_luxury_commerce(&self, p: PlayerId, k: CommerceType) -> i32 {
        self.player_civic_sum(p, |i| i.luxury_commerce[k.idx()])
    }

    /// The experience the civics of player `p` give its new units of unit combat `k` (Theocracy).
    pub fn player_civic_combat_experience(&self, p: PlayerId, k: UnitCombatType) -> i32 {
        self.player_civic_sum(p, |i| i.unit_combat_experience.iter().filter(|&&(c, _)| c == k).map(|&(_, n)| n).sum())
    }

    /// The percent the civics of its owner change yield `y` of city `c` by as things stand: while the
    /// state religion is the only one there (Theocracy), while the owner is at peace (Republic).
    pub fn city_civic_yield_modifier(&self, c: CityId, y: YieldType) -> i32 {
        let p = self.cities[c].owner;
        let mut sum = 0;
        for &civic in self.players[p].civics.iter().flatten() {
            let info = &self.d.civics[civic];
            let faith = info.one_faith_yield_modifier[y.idx()];
            if faith != 0 && self.city_has_one_faith(c) {
                sum += faith;
            }
            if y == YieldType::YIELD_COMMERCE && info.peace_commerce_modifier != 0 && self.team_at_peace(self.players[p].team) {
                sum += info.peace_commerce_modifier;
            }
        }
        sum
    }

    /// Whether the state religion of its owner is in city `c` and no other religion is.
    pub fn city_has_one_faith(&self, c: CityId) -> bool {
        let Some(state) = self.player_get_state_religion(self.cities[c].owner) else { return false };
        self.cities[c].has_religion[state] && self.city_religion_count(c) == 1
    }

    /// Whether a civic of player `p` keeps its cities content in a war against a team that follows
    /// another religion (Theocracy; [`Game::player_faith_differs`]).
    pub fn player_content_in_holy_wars(&self, p: PlayerId) -> bool {
        self.players[p].civics.iter().flatten().any(|&c| self.d.civics[c].no_religious_war_weariness)
    }

    /// Whether player `p` has a state religion, a member of team `other` has one, and none there has
    /// `p`'s.
    pub fn player_faith_differs(&self, p: PlayerId, other: TeamId) -> bool {
        let Some(ours) = self.player_get_state_religion(p) else { return false };
        let mut differs = false;
        for o in self.player_ids().filter(|&o| self.players[o].alive && self.players[o].team == other) {
            match self.player_get_state_religion(o) {
                Some(r) if r == ours => return false,
                Some(_) => differs = true,
                None => {}
            }
        }
        differs
    }

    /// What war and peace change for player `p`: the unhappiness of war weariness, and the commerce
    /// of a civic that wants peace (Republic).
    pub(crate) fn player_update_war_effects(&mut self, p: PlayerId) {
        self.player_update_war_weariness_percent_anger(p);
        if self.player_civic_sum(p, |i| i.peace_commerce_modifier) != 0 {
            self.player_update_commerce(p);
        }
    }

    /// Gives (`change` 1) or takes (-1) what `civic` gives the cities of player `p` for their
    /// buildings (Guilds).
    pub(crate) fn player_process_civic_buildings(&mut self, p: PlayerId, civic: CivicType, change: i32) {
        let info = &self.d.civics[civic];
        if info.guild_buildings.is_empty() {
            return;
        }
        for c in self.players[p].cities.clone() {
            let n: i32 = self.d.buildings.keys().filter(|&b| self.d.buildings[b].building_class_type.is_some_and(|k| info.guild_buildings.contains(&k))).map(|b| self.city_num_active_building(c, b)).sum();
            for y in 0..YieldType::NUM {
                self.city_change_base_yield_rate(c, YieldType::from_usize(y), info.guild_building_yield[y] * n * change);
            }
            self.city_update_building_commerce(c);
        }
    }

    /// Gives (`change` 1) or takes (-1) what `civic` of its owner gives city `c`, whatever it has
    /// built: its free specialists (Liberty), its Great People points (Pacifism). An outpost gets
    /// them when it is raised to a city.
    pub(crate) fn city_process_civic(&mut self, c: CityId, civic: CivicType, change: i32) {
        let d = self.d;
        let info = &d.civics[civic];
        if self.cities[c].outpost {
            return;
        }
        for &(s, n) in &info.free_specialists {
            self.city_change_free_specialist_count(c, s, n * change);
        }
        for &(class, n) in &info.city_great_people {
            let civ = self.city_civilization_type(c);
            if let Some(unit) = d.civilizations[civ].civilization_units(class, d.unit_classes[class].default_unit_index) {
                self.city_change_great_people_unit_rate(c, unit, n * change);
                self.cities[c].base_great_people_rate += n * change;
            }
        }
    }

    /// Gives a new city `c` what each civic of its owner gives every city ([`Game::city_process_civic`]).
    pub(crate) fn city_take_civics(&mut self, c: CityId) {
        for civic in self.players[self.cities[c].owner].civics.iter().flatten().copied().collect::<Vec<_>>() {
            self.city_process_civic(c, civic, 1);
        }
    }

    /// The food needed to grow at `population`: C++ `CvPlayer::getGrowthThreshold(iPopulation)`,
    /// times the civics' `growth_food_modifier` (Agrarianism).
    pub fn player_get_growth_threshold(&self, p: PlayerId, population: i32) -> i32 {
        let percent = (100 + self.player_civic_sum(p, |i| i.growth_food_modifier)).max(0);
        1.max(self.player_growth_threshold_before_civics(p, population) * percent / 100)
    }

    /// [`Game::player_get_growth_threshold`] under civics that leave it as it is.
    pub fn player_growth_threshold_before_civics(&self, p: PlayerId, population: i32) -> i32 {
        let d = self.d;

        let mut threshold = d.defines.base_city_growth_threshold + population * d.defines.city_growth_multiplier;

        threshold *= d.game_speeds[self.game_speed_type()].growth_percent;
        threshold /= 100;

        if !self.players[p].human && !self.player_is_barbarian(p) {
            threshold *= d.handicaps[self.handicap].ai_growth_percent;
            threshold /= 100;

        }

        1.max(threshold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;
    use crate::setup::GameSetup;
    use crate::unit::Unit;

    /// A game whose first `civs.len()` slots hold freshly reset players (C++ `reset`), alive
    /// on their own teams, with the given civilizations/leaders; other slots stay placeholders.
    fn game(civs: &[(&str, &str)]) -> Game {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, civs.len(), "WORLDSIZE_DUEL", 7);
        for (i, (civ, leader)) in civs.iter().enumerate() {
            setup.players[i].civ = Some(d.t::<CivilizationType>(civ));
            setup.players[i].leader = Some(d.t::<LeaderHeadType>(leader));
        }
        let mut g = Game::new(d, setup);
        let (n_players, n_teams) = (g.num_players(), g.num_teams());
        for i in 0..civs.len() {
            let p = PlayerId(i as u8);
            g.players[p] = Player::new(d, p, &g.setup.players[i], n_players, n_teams);
            g.players[p].alive = true;
            g.players[p].ever_alive = true;
            let t = g.players[p].team;
            g.teams[t].num_members = 1;
            g.teams[t].alive_count = 1;
            g.teams[t].ever_alive_count = 1;
        }
        g
    }

    fn bannor() -> Game {
        game(&[("CIVILIZATION_BANNOR", "LEADER_SABATHIEL")])
    }

    fn tech(g: &Game, name: &str) -> TechType {
        g.d.t::<TechType>(name)
    }

    #[test]
    fn growth_threshold_scales_with_speed_and_ai_difficulty() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);
        g.handicap = d.t::<HandicapType>("HANDICAP_DEITY");
        let speed = d.game_speeds[g.game_speed_type()].growth_percent;
        let base = |pop: i32| (d.defines.base_city_growth_threshold + pop * d.defines.city_growth_multiplier) * speed / 100;

        g.players[p].human = true;
        assert_eq!(g.player_get_growth_threshold(p, 3), base(3).max(1));

        g.players[p].human = false;
        let h = &d.handicaps[g.handicap];
        let ai = base(3) * h.ai_growth_percent / 100;
        assert_eq!(g.player_get_growth_threshold(p, 3), ai.max(1));
        assert_ne!(ai, base(3), "Deity AIs grow faster");
    }

    #[test]
    fn inflation_rate_keeps_second_order_terms() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);
        g.players[p].human = true;
        let speed = &d.game_speeds[g.game_speed_type()];
        let per_turn = speed.inflation_percent * d.handicaps[g.setup.players[0].handicap.unwrap()].inflation_percent / 100;
        let expected = |turns: i32| turns * per_turn / 100 + turns * (turns - 1) * per_turn * per_turn / 2000000;

        // (game turn + elapsed turns) / 2 + offset <= 0: no inflation yet
        g.setup.game_turn = 0;
        g.elapsed_game_turns = 0;
        assert!(speed.inflation_offset <= 0);
        assert_eq!(g.player_calculate_inflation_rate(p), 0);

        g.setup.game_turn = 400;
        g.elapsed_game_turns = 300;
        let turns = 350 + speed.inflation_offset;
        assert!(turns > 0);
        assert_eq!(g.player_calculate_inflation_rate(p), expected(turns));

        // max turns cap the turn count
        g.setup.max_turns = 200;
        assert_eq!(g.player_calculate_inflation_rate(p), expected(200 + speed.inflation_offset));
        g.setup.max_turns = 0;

        // events' inflation modifier
        g.players[p].inflation_modifier = 50;
        let per_turn_mod = per_turn * 150 / 100;
        assert_eq!(
            g.player_calculate_inflation_rate(p),
            turns * per_turn_mod / 100 + turns * (turns - 1) * per_turn_mod * per_turn_mod / 2000000
        );

        // the 32-bit product wraps instead of panicking
        g.setup.game_turn = 20000;
        g.elapsed_game_turns = 20000;
        let _ = g.player_calculate_inflation_rate(p);
    }

    #[test]
    fn unit_supply_and_its_exemptions() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);
        g.players[p].human = true;
        g.players[p].num_outside_units = d.defines.initial_free_outside_units + 7;
        let base = 7 * d.defines.initial_outside_unit_gold_percent / 100;
        assert_eq!(
            g.player_calculate_unit_supply_breakdown(p),
            UnitSupplyBreakdown { paid_units: 7, base_supply_cost: base, supply: base }
        );
        assert_eq!(g.player_calculate_unit_supply(p), base);

        g.players[p].human = false;
        let h = &d.handicaps[g.handicap];
        assert_eq!(g.player_calculate_unit_supply(p), base * h.ai_unit_supply_percent / 100);

        g.players[p].anarchy_turns = 1;
        assert_eq!(g.player_calculate_unit_supply(p), 0);
        g.players[p].anarchy_turns = 0;
        g.players[p].disable_production = 1;
        assert_eq!(g.player_calculate_unit_supply(p), 0);
    }

    #[test]
    fn unit_cost_counts_free_and_summoned_units() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);
        // 16 units, 3 of them summons (a duration: free in FfH)
        for i in 0..16 {
            let unit = Unit { duration: if i < 3 { 2 } else { 0 }, ..Unit::default() };
            let u = g.units.insert(unit);
            g.players[p].units.push(u);
        }
        let pl = &mut g.players[p];
        pl.human = true;
        pl.base_free_units = 1;
        pl.total_population = 9;
        pl.free_units_population_percent = 25; // 9 * 25 / 100 = 2
        pl.num_military_units = 5;
        pl.base_free_military_units = 2;
        pl.gold_per_unit = 2;
        pl.gold_per_military_unit = 3;
        pl.extra_unit_cost = 1;

        let h = &d.handicaps[g.setup.players[0].handicap.unwrap()];
        let free_units = h.free_units + 1 + 2 + 3;
        let paid_units = 0.max(16 - free_units);
        let support = (3 * 3 + paid_units * 2 + 1) * h.unit_cost_percent / 100;
        let b = g.player_calculate_unit_cost_breakdown(p);
        assert_eq!(
            b,
            UnitCostBreakdown {
                free_units,
                free_military_units: 2,
                paid_units,
                paid_military_units: 3,
                soldier_support_limit: 0,
                supported_soldiers: 0,
                soldier_support_saved: 0,
                base_unit_cost: paid_units * 2,
                military_cost: 9,
                extra_cost: 1,
                soldier_cost: 0,
                cost: support,
            }
        );
        assert!(paid_units > 0);
        assert_eq!(g.player_calculate_unit_cost(p), support);

        g.players[p].anarchy_turns = 1;
        assert_eq!(g.player_calculate_unit_cost(p), 0);
        g.players[p].anarchy_turns = 0;
        g.players[p].disable_production = 3;
        assert_eq!(g.player_calculate_unit_cost(p), 0);
    }

    #[test]
    fn commerce_rate_is_x100_and_folds_espionage_into_culture() {
        let mut g = bannor();
        let p = PlayerId(0);
        g.players[p].commerce_rate = [199, 450, 250, 120];
        assert_eq!(g.player_get_commerce_rate(p, CommerceType::COMMERCE_GOLD), 1);
        assert_eq!(g.player_get_commerce_rate(p, CommerceType::COMMERCE_RESEARCH), 4);
        // there is no espionage: its slot counts as culture
        assert_eq!(g.player_get_commerce_rate(p, CommerceType::COMMERCE_CULTURE), 3);
        assert_eq!(g.player_get_commerce_rate(p, CommerceType::COMMERCE_ESPIONAGE), 0);

        // FfH: while research is disabled every commerce rate reads 0
        g.players[p].disable_research = 2;
        for i in 0..CommerceType::NUM {
            assert_eq!(g.player_get_commerce_rate(p, CommerceType::from_usize(i)), 0);
        }
    }

    #[test]
    fn commerce_flexibility() {
        let mut g = bannor();
        let p = PlayerId(0);
        let t = g.players[p].team;
        assert!(!g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH), "no city founded yet");

        g.players[p].founded_first_city = true;
        // commerces.jsonc: only research has bFlexiblePercent
        assert!(g.player_is_commerce_flexible(p, CommerceType::COMMERCE_RESEARCH));
        assert!(!g.player_is_commerce_flexible(p, CommerceType::COMMERCE_GOLD));
        assert!(!g.player_is_commerce_flexible(p, CommerceType::COMMERCE_CULTURE));

        g.players[p].commerce_flexible_count[CommerceType::COMMERCE_CULTURE.idx()] = 1;
        assert!(g.player_is_commerce_flexible(p, CommerceType::COMMERCE_CULTURE));
        g.teams[t].commerce_flexible_count[CommerceType::COMMERCE_GOLD.idx()] = 1;
        assert!(g.player_is_commerce_flexible(p, CommerceType::COMMERCE_GOLD));

        // espionage: there is none
        g.players[p].commerce_flexible_count[CommerceType::COMMERCE_ESPIONAGE.idx()] = 1;
        assert!(!g.player_is_commerce_flexible(p, CommerceType::COMMERCE_ESPIONAGE));
    }

    #[test]
    fn can_research_follows_prerequisites_trade_and_religion() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);
        let t = g.players[p].team;
        let crafting = tech(&g, "TECH_CRAFTING");
        let mining = tech(&g, "TECH_MINING");

        // no city
        assert!(!g.player_can_research(p, crafting));

        g.players[p].founded_first_city = true;
        assert!(g.player_can_research(p, crafting));
        assert!(!g.player_can_research(p, mining), "OR prerequisite Crafting unknown");

        g.teams[t].has_tech[crafting] = true;
        assert!(!g.player_can_research(p, crafting), "already known");
        assert!(g.player_can_research(p, mining));

        assert!(!g.player_can_ever_research(p, tech(&g, "TECH_NEVER")), "bDisable");

        // FfH: religion techs need the state religion
        let hidden_paths = tech(&g, "TECH_HIDDEN_PATHS");
        assert!(!g.player_can_ever_research(p, hidden_paths));
        g.players[p].last_state_religion = Some(d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES"));
        g.players[p].state_religion_count = 1;
        assert!(g.player_can_ever_research(p, hidden_paths));

        // CvGameUtils.cannotResearch: Seafaring is for the Lanun only
        assert!(!g.player_can_ever_research(p, tech(&g, "TECH_SEAFARING")));
    }

    #[test]
    fn find_path_length_counts_missing_techs() {
        let mut g = bannor();
        let p = PlayerId(0);
        let t = g.players[p].team;
        let mining = tech(&g, "TECH_MINING");
        let archery = tech(&g, "TECH_ARCHERY"); // OR Hunting, Mining
        let earthmother = tech(&g, "TECH_WAY_OF_THE_EARTHMOTHER"); // AND Mining, Mysticism

        assert_eq!(g.player_find_path_length(p, mining, false), 2); // Crafting, Mining
        assert_eq!(g.player_find_path_length(p, archery, false), 3); // Exploration, Hunting, Archery
        assert_eq!(g.player_find_path_length(p, earthmother, false), 5);

        // known or queued techs count 0
        let (crafting, ancient_chants) = (tech(&g, "TECH_CRAFTING"), tech(&g, "TECH_ANCIENT_CHANTS"));
        g.teams[t].has_tech[crafting] = true;
        g.players[p].researching_tech[ancient_chants] = true;
        assert_eq!(g.player_find_path_length(p, earthmother, false), 3); // Mining, Mysticism, Earthmother
        g.players[p].researching_tech[earthmother] = true;
        assert_eq!(g.player_find_path_length(p, earthmother, false), 0);
    }

    #[test]
    fn push_research_queues_missing_prerequisites() {
        let mut g = bannor();
        let p = PlayerId(0);
        let t = g.players[p].team;
        g.players[p].founded_first_city = true;
        let crafting = tech(&g, "TECH_CRAFTING");
        let mining = tech(&g, "TECH_MINING");
        let mysticism = tech(&g, "TECH_MYSTICISM");
        let earthmother = tech(&g, "TECH_WAY_OF_THE_EARTHMOTHER");
        let agriculture = tech(&g, "TECH_AGRICULTURE");
        let husbandry = tech(&g, "TECH_ANIMAL_HUSBANDRY");
        for known in [crafting, tech(&g, "TECH_ANCIENT_CHANTS"), agriculture] {
            g.teams[t].has_tech[known] = true;
        }

        assert!(g.player_push_research(p, earthmother, false));
        assert_eq!(g.players[p].research_queue, vec![mining, mysticism, earthmother]);
        assert!(g.players[p].researching_tech[mining] && g.players[p].researching_tech[earthmother]);
        assert_eq!(g.player_get_current_research(p), Some(mining));
        assert_eq!(g.player_get_queue_position(p, mysticism), 2);

        // known or already queued techs change nothing (not even with bClear)
        assert!(g.player_push_research(p, crafting, false));
        assert!(g.player_push_research(p, mysticism, true));
        assert_eq!(g.players[p].research_queue.len(), 3);

        // bClear replaces the queue
        assert!(g.player_push_research(p, husbandry, true));
        assert_eq!(g.players[p].research_queue, vec![husbandry]);
        assert!(!g.players[p].researching_tech[mining]);

        // a tech the player can never research is refused
        assert!(!g.player_push_research(p, tech(&g, "TECH_HIDDEN_PATHS"), false));
        assert_eq!(g.players[p].research_queue, vec![husbandry]);

        g.player_pop_research(p, husbandry);
        assert_eq!(g.player_get_current_research(p), None);
        assert!(!g.players[p].researching_tech[husbandry]);
    }

    #[test]
    fn research_modifier_counts_met_teams_and_known_prerequisites() {
        let mut g = game(&[("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_KHAZAD", "LEADER_ARTURUS")]);
        let d = g.d;
        let p = PlayerId(0);
        let (t0, t1) = (g.players[p].team, g.players[PlayerId(1)].team);
        let mining = tech(&g, "TECH_MINING");
        let known_prereq = d.defines.tech_cost_known_prereq_modifier;

        assert_eq!(g.player_calculate_research_modifier(p, None), 100);
        assert_eq!(g.player_calculate_research_modifier(p, Some(mining)), 100);

        let crafting = tech(&g, "TECH_CRAFTING");
        g.teams[t0].has_tech[crafting] = true;
        assert_eq!(g.player_calculate_research_modifier(p, Some(mining)), 100 + known_prereq);

        // a team that knows the tech counts only once met (2 alive civ teams)
        g.teams[t1].has_tech[mining] = true;
        assert_eq!(g.player_calculate_research_modifier(p, Some(mining)), 100 + known_prereq);
        g.teams[t0].has_met[t1] = true;
        assert_eq!(
            g.player_calculate_research_modifier(p, Some(mining)),
            100 + d.defines.tech_cost_total_known_team_modifier / 2 + known_prereq
        );

        // The parts the screens show, and Inspiration's multiplying the sum (Bronze Working
        // Inspired; Mining, known, is not in its chain).
        let parts = g.player_research_modifier_parts(p, mining);
        assert_eq!((parts.known_by_others, parts.known_prereqs, parts.feature, parts.inspired), (d.defines.tech_cost_total_known_team_modifier / 2, known_prereq, 0, 0));
        assert_eq!(parts.total, g.player_calculate_research_modifier(p, Some(mining)));
        let bronze = tech(&g, "TECH_BRONZE_WORKING");
        g.teams[t0].has_tech[mining] = true;
        let before = g.player_research_modifier_parts(p, bronze);
        g.players[p].inspired = vec![bronze];
        let parts = g.player_research_modifier_parts(p, bronze);
        assert_eq!(parts.inspired, d.defines.inspiration_percent);
        assert_eq!(parts.total, before.total * (100 + parts.inspired) / 100);
    }

    #[test]
    fn modified_war_weariness() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);
        let world = (d.worlds[g.setup.world_size].war_weariness_modifier + 100).max(0);
        let base = 7 * d.defines.base_war_weariness_multiplier;

        g.players[p].human = true;
        assert_eq!(g.player_get_modified_war_weariness_percent_anger(p, 7), base * world / 100);

        g.setup.options[GameOptionType::GAMEOPTION_ALWAYS_WAR] = true;
        let forced = base * (d.defines.forced_war_war_weariness_modifier + 100).max(0) / 100;
        assert_eq!(g.player_get_modified_war_weariness_percent_anger(p, 7), forced * world / 100);
        g.setup.options[GameOptionType::GAMEOPTION_ALWAYS_WAR] = false;

        g.players[p].human = false;
        let h = &d.handicaps[g.handicap];
        assert_eq!(
            g.player_get_modified_war_weariness_percent_anger(p, 7),
            (base * world / 100) * h.ai_war_weariness_percent / 100
        );

        g.players[p].war_weariness_percent_anger = 30;
        assert_eq!(g.player_get_war_weariness_percent_anger(p), 30);
    }

    /// Picks the same tech for every research and free-tech choice.
    struct PickTech(TechType);

    impl crate::controller::Controller for PickTech {
        fn choose_research(&self, _g: &Game, _p: PlayerId) -> Option<TechType> {
            Some(self.0)
        }
    }

    #[test]
    fn choose_tech_is_a_human_only_popup() {
        let mut g = bannor();
        let p = PlayerId(0);
        let t = g.players[p].team;
        g.players[p].founded_first_city = true;
        let crafting = tech(&g, "TECH_CRAFTING");
        g.controllers[p] = std::sync::Arc::new(PickTech(crafting));

        // CvPlayer::addPopup deletes an AI player's popup: no research, no free tech
        g.players[p].human = false;
        g.player_choose_tech(p, 0);
        assert_eq!(g.player_get_current_research(p), None);
        g.player_choose_tech(p, 1);
        assert!(!g.teams[t].has_tech[crafting]);

        // a human picks the next research
        g.players[p].human = true;
        g.player_choose_tech(p, 0);
        assert_eq!(g.players[p].research_queue, vec![crafting]);
    }

    #[test]
    fn specialists_repeat_research_and_tech_free_units() {
        let mut g = bannor();
        let d = g.d;
        let p = PlayerId(0);

        let s = SpecialistType(0);
        let other = SpecialistType(1);
        let food = YieldType::YIELD_FOOD;
        let gold = CommerceType::COMMERCE_GOLD;
        g.players[p].specialist_extra_yield[s][food.idx()] = 2;
        g.players[p].specialist_extra_commerce[gold.idx()] = 1;
        g.players[p].specialist_type_extra_commerce[s][gold.idx()] = 3;
        assert_eq!(g.player_specialist_yield(p, s, food), d.specialists[s].yield_change[food.idx()] + 2);
        assert_eq!(g.player_specialist_commerce(p, s, gold), d.specialists[s].commerce_change[gold.idx()] + 4);
        assert_eq!(g.player_specialist_commerce(p, other, gold), d.specialists[other].commerce_change[gold.idx()] + 1);

        assert!(!g.player_is_current_research_repeat(p));
        g.players[p].research_queue = vec![tech(&g, "TECH_FUTURE_TECH")];
        assert!(g.player_is_current_research_repeat(p));

        let civ = d.t::<CivilizationType>("CIVILIZATION_BANNOR");
        let arcane_lore = tech(&g, "TECH_ARCANE_LORE"); // FirstFreeUnitClass UNITCLASS_SCIENTIST
        let free_unit = g.player_get_tech_free_unit(p, arcane_lore);
        assert!(free_unit.is_some());
        assert_eq!(free_unit, d.civ_unit(civ, d.t::<UnitClassType>("UNITCLASS_SCIENTIST")));
        assert_eq!(g.player_get_tech_free_unit(p, tech(&g, "TECH_AGRICULTURE")), None);
    }
}
