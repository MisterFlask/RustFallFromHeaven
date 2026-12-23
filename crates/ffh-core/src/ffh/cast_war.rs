//! This game's: the wars a cast would start ([`Game::unit_cast_wars`]), asked before it is cast:
//! the client warns its player, and the AI leaves alone a cast whose war it has not planned.
//!
//! A cast starts a war in two ways only. Damage does when it hurts a unit on its own team's land
//! ([`Game::spell_damage_war`], asked by `unit_do_damage` itself), and a few spell functions
//! declare one (`cf_start_war`, whose conditions are [`Game::cf_would_start_war`]). A spell
//! function that gains either needs its case in `Game::add_cast_wars`; the data's `causes_war`
//! only labels the spell in the client's lists.

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// A war a cast starts ([`Game::unit_cast_wars`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastWar {
    pub team: TeamId,
    /// The cast starts it whatever the dice say (but for a vanishing chance that all the damage
    /// rolls are 0); else it only may.
    pub certain: bool,
}

/// Of the spells Wonder may draw (`spell_wonder`), those that can start a war. (The others with
/// damage, Crush and Pillar of Fire, strike only tiles where every unit is at war with the caster.)
const WONDER_WARS: [&str; 8] = [
    "SPELL_CONTAGION",
    "SPELL_DESTROY_UNDEAD",
    "SPELL_EARTHQUAKE",
    "SPELL_MAELSTROM",
    "SPELL_RING_OF_FLAMES",
    "SPELL_SCORCH",
    "SPELL_SNOWFALL",
    "SPELL_TSUNAMI",
];

fn note(wars: &mut Vec<CastWar>, team: TeamId, certain: bool) {
    match wars.iter_mut().find(|w| w.team == team) {
        Some(w) => w.certain |= certain,
        None => wars.push(CastWar { team, certain }),
    }
}

impl Game {
    /// The wars unit `u` would start by casting `spell` where it stands, each team once: the teams
    /// not at war with it that its effects would declare war on, surely or by chance. It does not
    /// ask whether `u` can cast it. Empty for a spell cast at a target: its war is with whom the
    /// target belongs to.
    pub fn unit_cast_wars(&self, u: UnitId, spell: SpellType) -> Vec<CastWar> {
        let mut wars = Vec::new();
        let info = &self.d.spells[spell];
        if info.target.is_some() {
            return wars;
        }
        if let Some(here) = self.unit_plot_opt(u) {
            self.add_cast_wars(u, here, spell, &mut wars);
        }
        if info.miscast_chance + self.d.units[self.units[u].unit_type].miscast_chance > 0 {
            for w in &mut wars {
                w.certain = false;
            }
        }
        wars
    }

    fn add_cast_wars(&self, u: UnitId, here: PlotIdx, spell: SpellType, wars: &mut Vec<CastWar>) {
        let d = self.d;
        let info = &d.spells[spell];
        let owner = self.units[u].owner;
        let (x, y) = self.map.xy(here);
        let around = move |range: i32| (-range..=range).flat_map(move |dx| (-range..=range).map(move |dy| (dx, dy))).filter_map(move |(dx, dy)| self.plot_xy(x, y, dx, dy));

        // `unit_cast_damage`: not the caster's own tile.
        if info.damage != 0 {
            for q in around(info.range).filter(|&q| q != here) {
                for &t in &self.map.plots[q].units {
                    if !self.unit_is_immune_to_spell(t, u, spell) {
                        self.add_damage_war(u, t, info.damage_limit, info.damage_type, !info.resistable, wars);
                    }
                }
            }
        }

        match info.base.type_.as_str() {
            "SPELL_DESTROY_UNDEAD" => {
                let undead = d.t::<PromotionType>("PROMOTION_UNDEAD");
                let holy = d.t::<DamageType>("DAMAGE_HOLY");
                for q in around(1) {
                    for &t in &self.map.plots[q].units {
                        if self.units[t].race == Some(undead) {
                            self.add_damage_war(u, t, 100, Some(holy), true, wars);
                        }
                    }
                }
            }
            "SPELL_TSUNAMI" => {
                let cold = d.t::<DamageType>("DAMAGE_COLD");
                for q in around(2).filter(|&q| q != here && self.plot_is_adjacent_to_water(q)) {
                    for &t in &self.map.plots[q].units {
                        self.add_damage_war(u, t, 75, Some(cold), true, wars);
                    }
                }
            }
            "SPELL_EARTHQUAKE" => {
                for q in around(1) {
                    let plot = &self.map.plots[q];
                    if plot.plot_city.is_some() || plot.improvement_type.is_some() {
                        self.add_declared_war(owner, plot.owner, true, wars);
                    }
                }
            }
            "SPELL_SCORCH" => self.add_declared_war(owner, self.map.plots[here].owner, true, wars),
            // Only a failed attempt.
            "SPELL_KIDNAP" => {
                let victim = self.map.plots[here].plot_city.map(|c| self.cities[c].owner);
                self.add_declared_war(owner, victim, false, wars);
            }
            // Each piece of equipment by a roll: a unit's and a city's with its owner.
            "SPELL_STEAL" => {
                let team = self.unit_get_team(u);
                for &t in &self.map.plots[here].units {
                    let carries = || d.promotions.keys().any(|pr| crate::ffh::spells_b::can_steal(self, u, t, pr));
                    if self.unit_get_team(t) != team && carries() {
                        self.add_declared_war(owner, Some(self.units[t].owner), false, wars);
                    }
                }
                if let Some(c) = self.map.plots[here].plot_city {
                    let holds = || d.buildings.keys().any(|b| d.buildings[b].equipment && self.cities[c].num_real_building[b] > 0);
                    if self.city_team(c) != team && holds() {
                        self.add_declared_war(owner, Some(self.cities[c].owner), false, wars);
                    }
                }
            }
            "SPELL_WONDER" => {
                let mut drawn = Vec::new();
                for name in WONDER_WARS {
                    self.add_cast_wars(u, here, d.t::<SpellType>(name), &mut drawn);
                }
                for w in drawn {
                    note(wars, w.team, false);
                }
            }
            // `spellSacrificePyre` casts it.
            "SPELL_SACRIFICE_PYRE" => self.add_cast_wars(u, here, d.t::<SpellType>("SPELL_RING_OF_FLAMES"), wars),
            _ => {}
        }
    }

    /// The war of `cf_start_war(owner, victim)`.
    fn add_declared_war(&self, owner: PlayerId, victim: Option<PlayerId>, certain: bool, wars: &mut Vec<CastWar>) {
        let Some(victim) = victim else { return };
        if !self.cf_would_start_war(owner, victim) {
            return;
        }
        let (team, other) = (self.players[owner].team, self.players[victim].team);
        if self.cast_war_reaches(team, other) {
            note(wars, other, certain);
        }
    }

    /// The war of `unit_do_damage(t, .., start_war)`. `lands`: the spell always reaches `t` (it is
    /// not resisted).
    fn add_damage_war(&self, caster: UnitId, t: UnitId, damage_limit: i32, damage_type: Option<DamageType>, lands: bool, wars: &mut Vec<CastWar>) {
        if self.units[t].death_delay || self.units[t].damage >= damage_limit {
            return;
        }
        let Some(other) = self.spell_damage_war(caster, t) else { return };
        let team = self.unit_get_team(caster);
        if self.teams[team].at_war[other] || !self.cast_war_reaches(team, other) {
            return;
        }
        // It takes 1 point of damage: near-certain up to half resistance, impossible at 100%.
        let resist = self.unit_spell_damage_resist(t, damage_type);
        if resist < 100 {
            note(wars, other, lands && resist <= 50);
        }
    }

    /// Would `team_declare_war` go ahead: it does nothing to a crusade Host, under a truce, or
    /// between a vassal and its master.
    fn cast_war_reaches(&self, team: TeamId, other: TeamId) -> bool {
        !self.team_is_crusade_host(team)
            && !self.team_is_crusade_host(other)
            && !self.team_has_truce(team, other)
            && !self.teams[team].vassal[other]
            && !self.teams[other].vassal[team]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Map, MapInitData};
    use crate::setup::GameSetup;

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// Two civilizations at peace that have met, on empty grassland; the tiles x 10 and up are
    /// THEM's.
    fn border() -> Game {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
        setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
        let mut g = Game::new(d, setup);
        g.game_init();
        for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
            if g.units.contains(u) {
                g.unit_kill(u, false, None);
            }
        }
        g.map = Map::new(d, &MapInitData { grid_w: 20, grid_h: 11, ..Default::default() }, g.num_players(), g.num_teams());
        for q in g.map.plot_ids() {
            g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
            g.plot_set_terrain_type(q, d.t("TERRAIN_GRASS"), false);
        }
        g.map_recalculate_areas();
        g.update_plot_groups();
        for q in g.map.plot_ids().filter(|&q| g.map.xy(q).0 >= 10).collect::<Vec<_>>() {
            g.plot_set_owner(q, Some(THEM), false, false);
        }
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(a, b, false);
        assert!(!g.teams[a].at_war[b]);
        g
    }

    fn unit(g: &mut Game, p: PlayerId, t: &str, x: i32) -> UnitId {
        g.player_init_unit(p, g.d.t::<UnitType>(t), x, 5, None, None)
    }

    /// The war with THEM that `u` would start by casting `spell`: certain or not.
    fn war(g: &Game, u: UnitId, spell: &str) -> Option<bool> {
        let wars = g.unit_cast_wars(u, g.d.t::<SpellType>(spell));
        assert!(wars.len() <= 1 && wars.iter().all(|w| w.team == g.players[THEM].team), "{wars:?}");
        wars.first().map(|w| w.certain)
    }

    fn at_war(g: &Game) -> bool {
        g.teams[g.players[US].team].at_war[g.players[THEM].team]
    }

    /// Casts `spell` and checks that the war it was said to start came.
    fn casts_into_war(g: &mut Game, u: UnitId, spell: &str) {
        assert_eq!(war(g, u, spell), Some(true), "{spell}: said to start the war");
        g.unit_cast(u, g.d.t::<SpellType>(spell));
        assert!(at_war(g), "{spell}: starts it");
        if g.units.contains(u) {
            assert_eq!(war(g, u, spell), None, "{spell}: no new war once at war");
        }
    }

    #[test]
    fn damage_starts_a_war_with_the_victim_on_its_own_land() {
        // The caster's own tile is nobody's: what counts is whose land the victim is on.
        for spell in ["SPELL_SNOWFALL", "SPELL_RING_OF_FLAMES", "SPELL_SNOWFALL_GREATOR", "SPELL_SACRIFICE_PYRE"] {
            let mut g = border();
            let caster = unit(&mut g, US, "UNIT_ARCHMAGE", 9);
            assert_eq!(war(&g, caster, spell), None);
            let away = unit(&mut g, THEM, "UNIT_WARRIOR", 8);
            assert_eq!(war(&g, caster, spell), None, "{spell}: off its own land");
            g.unit_kill(away, false, None);
            let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 10);
            g.units[victim].damage = 100;
            assert_eq!(war(&g, caster, spell), None, "{spell}: past the damage it can do");
            g.units[victim].damage = 0;
            casts_into_war(&mut g, caster, spell);
        }
    }

    #[test]
    fn destroy_undead_and_earthquake_start_wars_across_the_border() {
        let mut g = border();
        let caster = unit(&mut g, US, "UNIT_MAGE", 9);
        unit(&mut g, THEM, "UNIT_WARRIOR", 10);
        assert_eq!(war(&g, caster, "SPELL_DESTROY_UNDEAD"), None, "a living unit");
        let bones = unit(&mut g, THEM, "UNIT_SKELETON", 10);
        assert_eq!(g.units[bones].race, Some(g.d.t::<PromotionType>("PROMOTION_UNDEAD")));
        casts_into_war(&mut g, caster, "SPELL_DESTROY_UNDEAD");

        let mut g = border();
        let caster = unit(&mut g, US, "UNIT_MAGE", 9);
        assert_eq!(war(&g, caster, "SPELL_EARTHQUAKE"), None, "bare land");
        let q = g.map.plot_xy(10, 5).unwrap();
        g.plot_set_improvement_type(q, Some(g.d.t("IMPROVEMENT_FARM")));
        casts_into_war(&mut g, caster, "SPELL_EARTHQUAKE");
    }

    #[test]
    fn scorch_starts_a_war_with_the_owner_of_the_tile() {
        let mut g = border();
        let caster = unit(&mut g, US, "UNIT_ADEPT", 9);
        assert_eq!(war(&g, caster, "SPELL_SCORCH"), None);
        let caster = unit(&mut g, US, "UNIT_ADEPT", 10);
        casts_into_war(&mut g, caster, "SPELL_SCORCH");
    }

    #[test]
    fn theft_and_wonder_only_risk_a_war() {
        let mut g = border();
        // On nobody's land: a theft needs no border.
        let thief = unit(&mut g, US, "UNIT_SCOUT", 5);
        let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 5);
        assert_eq!(war(&g, thief, "SPELL_STEAL"), None, "nothing to steal");
        let item = g.d.promotions.keys().find(|&pr| g.d.promotions[pr].equipment).unwrap();
        g.unit_set_has_promotion(victim, item, true);
        assert_eq!(war(&g, thief, "SPELL_STEAL"), Some(false));

        let mage = unit(&mut g, US, "UNIT_ARCHMAGE", 9);
        assert_eq!(war(&g, mage, "SPELL_WONDER"), None, "nobody to hurt");
        unit(&mut g, THEM, "UNIT_WARRIOR", 10);
        assert_eq!(war(&g, mage, "SPELL_WONDER"), Some(false));
        // A treaty of permanent peace holds against any cast.
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.teams[a].permanent_war_peace[b] = true;
        for (u, spell) in [(thief, "SPELL_STEAL"), (mage, "SPELL_WONDER"), (mage, "SPELL_SNOWFALL")] {
            assert_eq!(war(&g, u, spell), None);
        }
    }

    /// Under Permanent War or Peace and Always Peace no cast starts a war: the spell still does the
    /// rest (the entity audit, F1861).
    #[test]
    fn no_cast_starts_a_war_the_options_forbid() {
        for option in [GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE, GameOptionType::GAMEOPTION_ALWAYS_PEACE] {
            let mut g = border();
            g.setup.options[option] = true;
            let mage = unit(&mut g, US, "UNIT_ARCHMAGE", 9);
            let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 10);
            let adept = unit(&mut g, US, "UNIT_ADEPT", 10);
            for (u, spell) in [(adept, "SPELL_SCORCH"), (mage, "SPELL_SNOWFALL")] {
                assert_eq!(war(&g, u, spell), None, "{spell}");
                g.unit_cast(u, g.d.t::<SpellType>(spell));
                assert!(!at_war(&g), "{spell}");
            }
            assert!(g.units[victim].damage > 0, "Snowfall still hurts");
        }
    }

    /// What Steal leaves alone risks no war: a living Barnaxus's Pieces, and an item the thief has.
    #[test]
    fn what_steal_leaves_alone_risks_no_war() {
        let mut g = border();
        let salve = g.d.t::<PromotionType>("PROMOTION_HEALING_SALVE");
        let thief = unit(&mut g, US, "UNIT_SCOUT", 5);
        unit(&mut g, THEM, "UNIT_BARNAXUS", 5);
        assert_eq!(war(&g, thief, "SPELL_STEAL"), None, "his own Pieces");
        let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 5);
        g.unit_set_has_promotion(victim, salve, true);
        assert_eq!(war(&g, thief, "SPELL_STEAL"), Some(false));
        g.unit_set_has_promotion(thief, salve, true);
        assert_eq!(war(&g, thief, "SPELL_STEAL"), None, "he has one");
    }

    /// A failed theft from a city starts a war with the city's owner, whosever unit is the last on
    /// the tile (the thief himself, of a later player).
    #[test]
    fn a_theft_from_a_city_risks_war_with_its_owner() {
        let mut g = border();
        let d = g.d;
        let city = g.player_init_city(US, 5, 5, true, true);
        let crown = d.t::<BuildingType>("BUILDING_CROWN_OF_AKHARIEN");
        assert!(d.buildings[crown].equipment);
        g.city_set_num_real_building(city, crown, 1);
        let thief = unit(&mut g, THEM, "UNIT_SCOUT", 5);
        let here = g.unit_plot(thief);
        assert_eq!(g.map.plots[here].plot_city, Some(city));
        assert_eq!(g.map.plots[here].units.last(), Some(&thief));
        let steal = d.t::<SpellType>("SPELL_STEAL");
        let wars = g.unit_cast_wars(thief, steal);
        assert!(wars.len() == 1 && wars[0].team == g.players[US].team && !wars[0].certain, "{wars:?}");
        // (Each cast fails with a 21% chance; the thief puts what he took back.)
        for _ in 0..200 {
            if at_war(&g) {
                return;
            }
            g.unit_cast(thief, steal);
            let carried = d.t::<PromotionType>("PROMOTION_CROWN_OF_AKHARIEN");
            if !at_war(&g) {
                g.unit_set_has_promotion(thief, carried, false);
                g.city_set_num_real_building(city, crown, 1);
            }
        }
        panic!("200 thefts and no war");
    }

    /// Wonder's Maelstrom strikes the units within 2 plots, whoever's, to 30% damage, and so may
    /// start a war with a neutral that far away.
    #[test]
    fn wonder_s_maelstrom_reaches_two_plots() {
        let mut g = border();
        let mage = unit(&mut g, US, "UNIT_ARCHMAGE", 8);
        let ours = unit(&mut g, US, "UNIT_WARRIOR", 7);
        let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 10);
        assert_eq!(war(&g, mage, "SPELL_WONDER"), Some(false), "it may draw Maelstrom");
        assert_eq!(war(&g, mage, "SPELL_MAELSTROM"), Some(true));
        // (Several casts: one's damage roll can be 0.)
        for _ in 0..20 {
            g.unit_cast(mage, g.d.t::<SpellType>("SPELL_MAELSTROM"));
        }
        for u in [ours, victim] {
            assert_eq!(g.units[u].damage, 30, "to its limit");
        }
        assert_eq!(g.units[mage].damage, 0, "not its caster's plot");
        assert!(at_war(&g));
    }

    /// Spells that harm without damage start no war, and their data does not say they do.
    #[test]
    fn curses_start_no_war() {
        let mut g = border();
        let caster = unit(&mut g, US, "UNIT_ARCHMAGE", 9);
        let victim = unit(&mut g, THEM, "UNIT_WARRIOR", 10);
        g.units[victim].damage = 20;
        for spell in ["SPELL_HASTURS_RAZOR", "SPELL_SPORES", "SPELL_RAGE"] {
            assert!(!g.d.spells[g.d.t::<SpellType>(spell)].causes_war, "{spell}");
            assert_eq!(war(&g, caster, spell), None);
            g.unit_cast(caster, g.d.t::<SpellType>(spell));
            assert!(!at_war(&g), "{spell}");
        }
        assert!(g.d.spells[g.d.t::<SpellType>("SPELL_DESTROY_UNDEAD")].causes_war);
    }
}
