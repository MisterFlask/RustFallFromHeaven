//! Permanent city specialties and saved, deterministic pick-one-of-three offers.
use crate::{game::Game, ids::*};
use ffh_data::*;

pub const CLASS_XP: u8 = 0;
pub const WONDERS: u8 = 3;
pub const SETTLERS: u8 = 6;
pub const GREAT_PEOPLE: u8 = 7;
pub const SAGES: u8 = 8;
pub const CULTURE: u8 = 9;
pub const RELIGIONS: u8 = 11;
pub const NAVAL: u8 = 13;
pub const HEALING: u8 = 15;
pub const MOVEMENT: u8 = 16;
pub const FOOD: u8 = 17;
pub const POP_RUSH: u8 = 18;
pub const DRAFT: u8 = 19;
pub const GOLD_RUSH: u8 = 20;
// Retired ids are not reused: 1, 2, 4, 5, 10, 12 and 14.
pub const MANA: u8 = 21;
pub const DOUBLE_GROWTH: u8 = 22;
pub const SPECIALTIES: [u8; 16] = [CLASS_XP, WONDERS, SETTLERS, GREAT_PEOPLE, SAGES,
    CULTURE, RELIGIONS, NAVAL, HEALING, MOVEMENT, FOOD, POP_RUSH, DRAFT, GOLD_RUSH,
    MANA, DOUBLE_GROWTH];

/// What the perks give (docs/SPECIALTIES.md, section 3).
pub const PERK_FOOD: i32 = 3;
pub const PERK_CLASS_XP: i32 = 5;
pub const PERK_NAVAL_XP: i32 = 3;
pub const PERK_SPECIALIST_RESEARCH: i32 = 2;
pub const PERK_RELIGION_CULTURE: i32 = 3;
pub const PERK_RELIGION_GOLD: i32 = 3;
/// The population a perk's draft leaves in its city at the least.
pub const PERK_DRAFT_FLOOR: i32 = 3;
/// Production per citizen spent on a rush, at Normal speed, on top of the rules' own.
pub const PERK_RUSH_PRODUCTION: i32 = 30;
/// Turns between a perk's drafts at Normal speed ([`Game::specialty_draft_turns`]).
const PERK_DRAFT_TURNS: i32 = 10;
/// The unit classes a Class Academy is rolled from: its owner's most numerous.
const PERK_CLASSES: usize = 3;
/// Unowned land tiles that yield food, in a new city's reach, that make a site worth settling.
const SITE_LAND: usize = 8;

/// The culture level (its index: Developing) at which a city chooses its perk, before its owner's
/// traits ([`Game::player_perk_culture_level`]).
pub const PERK_CULTURE_LEVEL: i32 = 3;

impl Game {
    pub fn city_has_specialty(&self, c: CityId, s: u8) -> bool { self.cities[c].specialty == Some(s) }

    pub fn specialty_text(&self, s: u8, class: Option<UnitCombatType>, mana: Option<BonusType>) -> String {
        if s == CLASS_XP {
            let name = class.map(|k| {
                let key = &self.d.unit_combats[k].base.description;
                let text = self.d.text.name(key);
                if text.starts_with("TXT_KEY_") { self.d.unit_combats[k].base.type_.trim_start_matches("UNITCOMBAT_") } else { text }
            }).unwrap_or("Class");
            return format!("{name} units trained here get +{PERK_CLASS_XP} XP.");
        }
        if s == MANA {
            let name = mana.map(|b| self.d.text.name(&self.d.bonuses[b].base.description)).unwrap_or("mana");
            return format!("This city provides 1 {name}.");
        }
        match s {
            DOUBLE_GROWTH => "When this city grows, it gains 2 population if its happiness limit has room for both.",
            WONDERS => "Wonders are built here at 1.5x speed.",
            SETTLERS => "This city keeps growing while it trains settlers, and the cities they found start at size 2.",
            GREAT_PEOPLE => "Great Person points are doubled here.",
            SAGES => return format!("Each specialist in this city gives +{PERK_SPECIALIST_RESEARCH} research.\nThis city can have unlimited Sages."),
            CULTURE => "1.5x culture in this city.",
            RELIGIONS => return format!("Each religion in this city gives +{PERK_RELIGION_CULTURE} culture and +{PERK_RELIGION_GOLD} gold."),
            NAVAL => return format!("Naval units trained here get +1 movement and +{PERK_NAVAL_XP} XP."),
            HEALING => "Friendly units in this city heal fully each turn.",
            MOVEMENT => "Friendly units move at double speed in this city's cultural radius.",
            FOOD => return format!("This city gains +{PERK_FOOD} food each turn."),
            POP_RUSH => return format!("Rushing production with population here gives +{} production per population.\nRequires the Slavery civic.", self.at_hurry_speed(PERK_RUSH_PRODUCTION)),
            DRAFT => return format!("This city can draft one unit every {} turns with no unhappiness, in addition to civic drafts.\nThe draft must leave at least {PERK_DRAFT_FLOOR} population.", self.specialty_draft_turns()),
            GOLD_RUSH => "Rushing production with gold costs half here and requires no civic.",
            _ => "",
        }.into()
    }

    /// The classes a Class Academy in city `c` is rolled from: of those the city can train (by a
    /// unit without a limit on its number; not ships, which are the Fleet Academy's), the
    /// [`PERK_CLASSES`] its owner has the most soldiers of, or all when it has none.
    pub fn city_specialty_classes(&self, c: CityId) -> Vec<UnitCombatType> {
        let d = self.d;
        let mut classes = Vec::new();
        for u in d.units.keys() {
            let info = &d.units[u];
            let Some(k) = info.unit_combat_type else { continue };
            // (A golem gains no XP: it asks for no academy.)
            if info.no_experience || info.no_promotions || classes.contains(&k) || info.domain_type == Some(DomainType::DOMAIN_SEA) || info.unit_class_type.is_some_and(|k| crate::utils::is_limited_unit_class(d, k)) { continue; }
            if self.city_can_train(c, u, false, false, false, false) { classes.push(k); }
        }
        classes.sort();
        let fielded = |k: UnitCombatType| self.players[self.cities[c].owner].units.iter()
            .filter(|&&u| !self.unit_is_city_guard(u) && self.unit_promotion_combat_type(u) == Some(k)).count();
        let mut most: Vec<_> = classes.iter().map(|&k| (fielded(k), k)).filter(|&(n, _)| n > 0).collect();
        if most.is_empty() { return classes; }
        most.sort_by_key(|&(n, k)| (std::cmp::Reverse(n), k));
        most.truncate(PERK_CLASSES);
        let mut classes: Vec<_> = most.into_iter().map(|(_, k)| k).collect();
        classes.sort();
        classes
    }

    /// Whether player `p` has land left to settle: a revealed plot it can found a city on, with at
    /// least [`SITE_LAND`] unowned land tiles that yield food in the new city's reach.
    pub fn player_has_city_site(&self, p: PlayerId) -> bool {
        let team = self.players[p].team;
        self.map.plot_ids().any(|q| {
            let plot = &self.map.plots[q];
            if !plot.revealed[team] || self.plot_is_water(q) { return false; }
            let (x, y) = self.map.xy(q);
            self.player_can_found(p, x, y, false) && (0..crate::utils::NUM_CITY_PLOTS_RADIUS_2 as usize)
                .filter_map(|i| self.plot_city(x, y, i))
                .filter(|&r| { let r = &self.map.plots[r]; r.owner.is_none() && r.plot_type != PlotType::PLOT_OCEAN && r.yields[YieldType::YIELD_FOOD.idx()] > 0 })
                .count() >= SITE_LAND
        })
    }

    pub fn city_specialty_eligible(&self, c: CityId, s: u8) -> bool {
        match s {
            CLASS_XP => !self.city_specialty_classes(c).is_empty(),
            NAVAL => self.city_is_coastal(c, 0),
            MANA => !self.player_missing_manas(self.cities[c].owner).is_empty(),
            RELIGIONS => self.city_religion_count(c) > 0,
            SETTLERS => self.player_has_city_site(self.cities[c].owner),
            // Cities of a player that ignores food (Fallow) never grow by food.
            FOOD | DOUBLE_GROWTH => !self.players[self.cities[c].owner].ignore_food,
            POP_RUSH => self.player_may_ever_rush_population(self.cities[c].owner),
            _ => SPECIALTIES.contains(&s),
        }
    }

    /// The culture level (its index) at which player `p`'s cities choose their perk:
    /// [`PERK_CULTURE_LEVEL`], changed by its traits (Organized: one level earlier), at least 1.
    pub fn player_perk_culture_level(&self, p: PlayerId) -> usize {
        let change: i32 = self.d.traits.keys().filter(|&t| self.players[p].traits[t]).map(|t| self.d.traits[t].city_perk_level_change).sum();
        (PERK_CULTURE_LEVEL + change).max(1) as usize
    }

    /// Only chosen specialties reserve an entry. Exhaustion permits repeats so every city gets
    /// three choices; choices themselves are always distinct. Unchosen offers reserve nothing.
    pub fn city_offer_specialty(&mut self, c: CityId) {
        if self.cities[c].outpost || self.cities[c].specialty.is_some() { return; }
        let owner = self.cities[c].owner;
        if self.cities[c].culture_level.is_none_or(|l| l.idx() < self.player_perk_culture_level(owner)) { return; }
        let used: Vec<u8> = self.players[owner].cities.iter().filter(|&&o| o != c).filter_map(|&o| self.cities[o].specialty).collect();
        let eligible: Vec<u8> = SPECIALTIES.into_iter().filter(|&s| self.city_specialty_eligible(c, s)).collect();
        let mut pool: Vec<u8> = eligible.iter().copied().filter(|s| !used.contains(s)).collect();
        let unused = pool.len();
        let mut repeats: Vec<_> = eligible.into_iter().filter(|s| used.contains(s)).collect();
        // A previously offered option may have been chosen in another city. Keep all three
        // offers stable until that happens, including across saves and repeated queries. A city
        // taken by a player that ignores food draws anew where the offer holds a food entry, as does
        // one whose owner can no longer come to rush with population.
        let dead = |s: u8| matches!(s, FOOD | DOUBLE_GROWTH | POP_RUSH) && !self.city_specialty_eligible(c, s);
        if self.cities[c].specialty_options.len() == 3 && self.cities[c].specialty_options.iter().all(|(s, _, _)| SPECIALTIES.contains(s) && !dead(*s) && (!used.contains(s) || unused < 3)) {
            if !self.players[owner].human { self.ai_choose_specialty(c); }
            return;
        }
        let mut options = Vec::new();
        while options.len() < 3 && (!pool.is_empty() || !repeats.is_empty()) {
            if pool.is_empty() { pool.append(&mut repeats); }
            let i = self.soren_rand_num(pool.len() as i32, "City specialty") as usize;
            let s = pool.remove(i);
            let class = if s == CLASS_XP {
                let classes = self.city_specialty_classes(c);
                Some(classes[self.soren_rand_num(classes.len() as i32, "Specialty class") as usize])
            } else { None };
            let mana = if s == MANA {
                let manas = self.player_missing_manas(owner);
                Some(manas[self.soren_rand_num(manas.len() as i32, "Specialty mana") as usize])
            } else { None };
            options.push((s, class, mana));
        }
        self.cities[c].specialty_options = options;
        if !self.players[owner].human {
            self.ai_choose_specialty(c);
        }
    }

    /// The AI's choice among city `c`'s offers: its controller's
    /// ([`crate::controller::Controller::choose_specialty`]), else a modest local one: food, specialists and existing
    /// military production first.
    fn ai_choose_specialty(&mut self, c: CityId) {
        let asked = self.controller(self.cities[c].owner).choose_specialty(self, c).filter(|&i| i < self.cities[c].specialty_options.len());
        let pick = asked.unwrap_or_else(|| self.cities[c].specialty_options.iter().enumerate().max_by_key(|(_, (s, _, _))| match *s { FOOD => 100, GREAT_PEOPLE => 70 + self.cities[c].population, CLASS_XP => 60, DRAFT => 0, _ => 40 }).map(|(i, _)| i).unwrap_or(0));
        self.city_choose_specialty(c, pick);
    }

    pub fn city_choose_specialty(&mut self, c: CityId, option: usize) -> bool {
        if self.cities[c].specialty.is_some() { return false; }
        let Some(&(s, class, mana)) = self.cities[c].specialty_options.get(option) else { return false; };
        if !SPECIALTIES.contains(&s) || (s == MANA && !mana.is_some_and(|b| self.city_specialty_manas().contains(&b))) { return false; }
        self.cities[c].specialty = Some(s);
        self.cities[c].specialty_class = class;
        self.cities[c].specialty_mana = mana;
        // (The first draft is ready at once, whatever the speed.)
        if s == DRAFT { self.cities[c].specialty_draft_turn = self.game_turn() - self.specialty_draft_turns(); }
        if s == MANA { self.city_change_free_bonus(c, mana.unwrap(), 1); }
        self.cities[c].specialty_options.clear();
        self.city_update_yield(c);
        self.city_update_commerces(c);
        self.cities[c].ai_assign_work_dirty = true;
        let owner = self.cities[c].owner;
        // Refresh conflicting offers immediately; no command can choose a stale duplicate.
        for o in self.players[owner].cities.clone() { if o != c && !self.cities[o].specialty_options.is_empty() { self.city_offer_specialty(o); } }
        true
    }

    /// Typed mana resources, excluding raw mana, in deterministic data order.
    pub fn city_specialty_manas(&self) -> Vec<BonusType> {
        self.d.bonuses.keys().filter(|&b| self.d.bonuses[b].bonus_class_type
            .is_some_and(|k| k.i() == self.d.defines.bonusclass_mana)).collect()
    }

    /// The typed mana player `p` has none of: what a mana perk is rolled from.
    pub fn player_missing_manas(&self, p: PlayerId) -> Vec<BonusType> {
        self.city_specialty_manas().into_iter().filter(|&b| !self.player_has_bonus(p, b)).collect()
    }

    /// Whether city `c` may have any number of specialists of type `s`: its owner's civics, or the
    /// Scholars' Guild for Sages.
    pub fn city_specialist_unlimited(&self, c: CityId, s: SpecialistType) -> bool {
        self.player_is_specialist_valid(self.cities[c].owner, s)
            || (self.city_has_specialty(c, SAGES) && s == self.d.t::<SpecialistType>("SPECIALIST_SCIENTIST"))
    }

    /// The perk's commerce of kind `commerce` from the religions in city `c`.
    pub fn city_specialty_religion_commerce(&self, c: CityId, commerce: CommerceType) -> i32 {
        if !self.city_has_specialty(c, RELIGIONS) { return 0; }
        self.city_religion_count(c) * match commerce {
            CommerceType::COMMERCE_CULTURE => PERK_RELIGION_CULTURE,
            CommerceType::COMMERCE_GOLD => PERK_RELIGION_GOLD,
            _ => 0,
        }
    }

    /// One food threshold buys one growth event: the perk's second citizen comes when there is room
    /// for both, else the city grows by one as any other.
    pub fn city_population_growth(&self, c: CityId) -> i32 {
        if !self.city_has_specialty(c, DOUBLE_GROWTH) { return 1; }
        let happy = self.city_happy_level(c);
        let healthy = self.city_good_health(c);
        let room = self.city_unhappy_level(c, 2) <= happy
            && (!self.city_ai_is_emphasize_avoid_unhealthy_citizens(c) || self.city_bad_health(c, false, 2) <= healthy)
            && (!self.cities[c].outpost || self.cities[c].population + 2 <= self.d.defines.outpost_max_pop);
        if room { 2 } else { 1 }
    }

    /// Whether plot `p` is in the cultural radius of a city of `team` with the movement specialty,
    /// on `team`'s land. Every move cost asks it, so the plot's owner is tested first (most plots a
    /// path search enters are not the team's) and only the team's cities are read.
    pub fn specialty_fast_plot(&self, p: PlotIdx, team: TeamId) -> bool {
        if !self.map.plots[p].owner.is_some_and(|o| self.players[o].team == team) {
            return false;
        }
        let (x, y) = self.map.xy(p);
        self.players.iter().filter(|pl| pl.team == team).flat_map(|pl| pl.cities.iter()).any(|&c| {
            let c = &self.cities[c];
            c.specialty == Some(MOVEMENT) && self.plot_distance(c.x, c.y, x, y) <= c.culture_level.map_or(0, |l| l.idx() as i32)
        })
    }
}

impl Game {
    pub fn city_specialty_can_hurry(&self, c: CityId, h: HurryType) -> bool {
        self.city_has_specialty(c, GOLD_RUSH) && self.d.hurries[h].gold_per_production > 0
    }
    /// Production from each citizen that city `c` spends on rush `h`, before the city's own modifiers.
    pub fn city_production_per_population(&self, c: CityId, h: HurryType) -> i32 {
        let base = self.d.hurries[h].production_per_population;
        let perk = if base > 0 && self.city_has_specialty(c, POP_RUSH) { PERK_RUSH_PRODUCTION } else { 0 };
        self.at_hurry_speed(base + perk)
    }
    /// Whether player `p` can, now or later, run a civic that rushes with population (Slavery): its
    /// alignment allows one, and it knows or can research the technology.
    pub fn player_may_ever_rush_population(&self, p: PlayerId) -> bool {
        let d = self.d;
        let (alignment, team) = (self.players[p].alignment, self.players[p].team);
        d.civics.iter().any(|i| {
            d.hurries.keys().any(|h| i.hurry[h] && d.hurries[h].production_per_population > 0)
                && i.block_alignment.is_none_or(|a| alignment != Some(a))
                && i.prereq_alignment.is_none_or(|a| alignment == Some(a))
                && i.tech_prereq.is_none_or(|t| self.team_is_has_tech(team, Some(t)) || self.player_can_ever_research(p, t))
        })
    }
    pub fn city_specialty_draft_ready(&self, c: CityId) -> bool {
        self.city_has_specialty(c, DRAFT) && self.game_turn() - self.cities[c].specialty_draft_turn >= self.specialty_draft_turns()
    }
    /// Turns between a perk's drafts: 10 at Normal speed, scaled as the cost of units is.
    pub fn specialty_draft_turns(&self) -> i32 {
        ((PERK_DRAFT_TURNS * self.d.game_speeds[self.game_speed_type()].train_percent + 50) / 100).max(1)
    }
}
