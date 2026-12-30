//! Batch B8's cards (docs/CARDS.md, section 5): Rite of the Necropolis, Wake the Hill Clans, the
//! Usurper's Crown, Oath of Fealty and Call the Aifon (world spells), and the Armageddon cards The
//! Scaled Kingdom, The Brood and The Falling of the Wings (the Scorched Host). Each test builds its
//! situation by hand on a generated duel map, casts the world spell through the rules (`unit_can_cast`, `unit_cast`,
//! `unit_cast_at`) or fires the Armageddon card, and checks what it makes and the rules it brings.

use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::ffh::cards::new_civs_2 as nc;
use ffh_core::ffh::cards::world;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
}

fn world() -> World {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 9));
    g.game_init();
    World { g, p0: PlayerId(0), p1: PlayerId(1) }
}

impl World {
    /// `p`'s team knows card `card` (TECH_CARD_<card>).
    fn card(&mut self, p: PlayerId, card: &str) {
        let tech = self.g.d.t::<TechType>(&format!("TECH_CARD_{card}"));
        let team = self.g.players[p].team;
        self.g.team_set_has_tech(team, tech, true, Some(p), false, false);
    }

    /// A unit of `p`'s on the map: the caster.
    fn caster(&self, p: PlayerId) -> UnitId {
        *self.g.players[p].units.iter().find(|&&u| self.g.unit_plot_opt(u).is_some()).expect("a unit")
    }

    fn spell(&self, name: &str) -> SpellType {
        self.g.d.t::<SpellType>(name)
    }

    /// A city of `p`'s on the best free unowned site of the land, away from `taken`.
    fn city(&mut self, p: PlayerId, taken: &[PlotIdx]) -> CityId {
        let land: Vec<PlotIdx> = self.g.map.plot_ids().filter(|&q| !self.g.plot_is_water(q)).collect();
        let site = world::best_sites(&self.g, &land, 1, None, taken)[0];
        let (x, y) = self.g.map.xy(site);
        self.g.player_init_city(p, x, y, true, true)
    }

    /// Casts world spell `name` with a unit of `p`'s; the player it gave birth to.
    fn cast(&mut self, p: PlayerId, name: &str) -> PlayerId {
        let spell = self.spell(name);
        let u = self.caster(p);
        let np = world::next_player(&self.g);
        assert!(self.g.unit_can_cast(u, spell, false), "{name} can be cast");
        self.g.unit_cast(u, spell);
        assert!(self.g.players[np].alive, "{name}: the new civilization lives");
        assert!(!self.g.unit_can_cast(u, spell, false), "{name} is cast once");
        np
    }

    fn civ(&self, p: PlayerId) -> &str {
        let c = self.g.player_get_civilization_type(p).unwrap();
        &self.g.d.civilizations[c].base.type_
    }

    fn units_of(&self, p: PlayerId, name: &str) -> Vec<UnitId> {
        let t = self.g.d.t::<UnitType>(name);
        self.g.players[p].units.iter().copied().filter(|&u| self.g.units[u].unit_type == t).collect()
    }

    fn has(&self, u: UnitId, promotion: &str) -> bool {
        self.g.units[u].has_promotion[self.g.d.t::<PromotionType>(promotion)]
    }

    /// City `c` has a building of class `class`.
    fn has_class(&self, c: CityId, class: &str) -> bool {
        let d = self.g.d;
        let class = d.t::<BuildingClassType>(class);
        d.buildings.keys().any(|b| d.buildings[b].building_class_type == Some(class) && self.g.city_num_building(c, b) > 0)
    }

    fn vassal(&self, p: PlayerId, master: PlayerId) -> bool {
        self.g.teams[self.g.players[p].team].vassal[self.g.players[master].team]
    }

    fn dist(&self, a: PlotIdx, b: PlotIdx) -> i32 {
        let ((ax, ay), (bx, by)) = (self.g.map.xy(a), self.g.map.xy(b));
        self.g.plot_distance(ax, ay, bx, by)
    }

    fn hero(&self, p: PlayerId, name: &str) -> UnitId {
        let heroes = self.units_of(p, name);
        assert_eq!(heroes.len(), 1, "one {name}");
        assert!(self.has(heroes[0], "PROMOTION_HERO"), "{name} is a hero");
        heroes[0]
    }

    fn stat(&self, u: UnitId, s: StatType) -> i32 {
        self.g.d.units[self.g.units[u].unit_type].stats.unwrap()[s.idx()]
    }

    /// A `cols` x `rows` block of open land (unowned, no peak, no unit or city; not in `avoid`),
    /// row by row, made flat and cleared of its resources and improvements.
    fn block(&mut self, cols: i32, rows: i32, avoid: &[PlotIdx]) -> Vec<PlotIdx> {
        let g = &self.g;
        let open = |q: PlotIdx| {
            let p = &g.map.plots[q];
            !g.plot_is_water(q) && !g.plot_is_peak(q) && p.owner.is_none() && p.units.is_empty() && p.plot_city.is_none() && !avoid.contains(&q)
        };
        let block = g
            .map
            .plot_ids()
            .find_map(|q| {
                let (x, y) = g.map.xy(q);
                let plots: Option<Vec<PlotIdx>> = (0..cols * rows).map(|i| g.map.plot_xy(x + i % cols, y + i / cols).filter(|&t| open(t))).collect();
                plots.filter(|p| { let mut s = p.clone(); s.sort(); s.dedup(); s.len() == (cols * rows) as usize })
            })
            .expect("a block of open land");
        for &q in &block {
            self.g.plot_set_bonus_type(q, None);
            self.g.plot_set_improvement_type(q, None);
            if self.g.plot_is_hills(q) {
                self.g.plot_set_plot_type(q, PlotType::PLOT_LAND, true);
            }
        }
        block
    }

    /// `plots` and the plots within 2 of them: a block found away from them touches none.
    fn margin(&self, plots: &[PlotIdx]) -> Vec<PlotIdx> {
        let mut out = Vec::new();
        for &q in plots {
            let (x, y) = self.g.map.xy(q);
            out.extend((0..25).filter_map(|i| self.g.map.plot_xy(x + i % 5 - 2, y + i / 5 - 2)));
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Rite of the Necropolis.

/// Player 0's capital and four City Ruins on free sites; the Necropolis cast on them.
fn necropolis(w: &mut World) -> (PlayerId, Vec<PlotIdx>) {
    let d = w.g.d;
    let capital = w.city(w.p0, &[]);
    let cap = w.g.city_plot(capital);
    let land: Vec<PlotIdx> = w.g.map.plot_ids().filter(|&q| !w.g.plot_is_water(q)).collect();
    let sites = world::best_sites(&w.g, &land, 4, None, &[cap]);
    assert_eq!(sites.len(), 4);
    let ruins = d.t::<ImprovementType>("IMPROVEMENT_CITY_RUINS");
    w.card(w.p0, "RITE_OF_THE_NECROPOLIS");
    let spell = w.spell("SPELL_RITE_OF_THE_NECROPOLIS");
    for &q in &sites[..2] {
        w.g.plot_set_improvement_type(q, Some(ruins));
    }
    assert!(!w.g.unit_can_cast(w.caster(w.p0), spell, false), "two ruins are not enough");
    for &q in &sites[2..] {
        w.g.plot_set_improvement_type(q, Some(ruins));
    }
    let mut nearest = sites.clone();
    nearest.sort_by_key(|&q| (w.dist(q, cap), q));
    let named = nc::necropolis_sites(&w.g, w.p0).expect("three ruins");
    assert_eq!(named, nearest[..3], "the three ruins nearest the capital");
    (w.cast(w.p0, "SPELL_RITE_OF_THE_NECROPOLIS"), named)
}

#[test]
fn the_necropolis_rises_on_the_ruins_nearest_the_capital() {
    let mut w = world();
    let d = w.g.d;
    let (np, ruins) = necropolis(&mut w);
    assert_eq!(w.civ(np), "CIVILIZATION_NECROPOLIS");
    let cities = w.g.players[np].cities.clone();
    assert_eq!(cities.len(), 3);
    for &c in &cities {
        let plot = w.g.city_plot(c);
        assert!(ruins.contains(&plot), "on a ruin");
        assert_eq!(w.g.map.plots[plot].improvement_type, None, "the ruins are built over");
        assert_eq!(w.g.cities[c].population, nc::NECROPOLIS_POPULATION);
        assert!(w.has_class(c, "BUILDINGCLASS_WALLS"));
    }
    assert_eq!(w.units_of(np, "UNIT_PYRE_ZOMBIE").len(), 6, "two Pyre Zombies a city");
    let lich = w.hero(np, "UNIT_LICH_PRINCE");
    assert!(w.has(lich, "PROMOTION_IMMORTAL") && w.has(lich, "PROMOTION_UNDEAD"));
    assert_eq!(w.stat(lich, StatType::Magic), 70);
    assert_eq!(d.units[w.g.units[lich].unit_type].magic.spell, Some(d.t::<SpellType>("SPELL_DEATH_GRIP")), "Death II's battle spell");
    assert_eq!(w.g.unit_plot(lich), w.g.city_plot(cities[0]), "the hero in the capital");
    assert!(w.g.players[np].ignore_food, "Fallow: its cities need no food");
    assert!(!w.vassal(np, w.p0), "no vassal");
    assert_eq!(w.g.players[np].parent, Some(w.p0));
    assert_eq!(w.g.players[np].ai_attitude_extra[w.p0], nc::ATTITUDE);
    assert_eq!(w.g.players[np].alignment_attitude[AlignmentType::ALIGNMENT_GOOD], nc::NECROPOLIS_GOOD_ATTITUDE);
    // Evil or neutral, and exiled from True Wonders (new-civ spawner).
    let card = d.t::<TechType>("TECH_CARD_RITE_OF_THE_NECROPOLIS");
    assert_eq!(d.techs[card].card.as_ref().unwrap().block_alignment, Some(AlignmentType::ALIGNMENT_GOOD));
    assert!(!ffh_core::deck::is_true_wonder(d, card));
}

#[test]
fn the_dead_of_a_battle_on_the_necropoliss_land_rise_as_its_zombies() {
    let mut w = world();
    let d = w.g.d;
    let (np, _) = necropolis(&mut w);
    let c = w.g.players[np].cities[0];
    let city = w.g.city_plot(c);
    let (cx, cy) = (w.g.cities[c].x, w.g.cities[c].y);
    let field = (0..9)
        .filter_map(|i| w.g.map.plot_xy(cx + i % 3 - 1, cy + i / 3 - 1))
        .find(|&q| q != city && w.g.map.plots[q].owner == Some(np) && !w.g.plot_is_water(q) && !w.g.plot_is_impassable(q) && w.g.map.plots[q].units.is_empty())
        .expect("a plot of the Necropolis's beside its capital");
    let (nt, t1) = (w.g.players[np].team, w.g.players[w.p1].team);
    w.g.team_meet(nt, t1, false);
    w.g.team_declare_war(t1, nt, false, None);
    let (fx, fy) = w.g.map.xy(field);
    let warrior = w.g.player_init_unit(w.p1, d.t::<UnitType>("UNIT_WARRIOR"), fx, fy, None, None);
    let zombie = w.units_of(np, "UNIT_PYRE_ZOMBIE")[0];
    assert_eq!(nc::necropolis_risers(&w.g, field, [warrior].into_iter()), Some((np, 1)), "a living unit rises");
    assert_eq!(nc::necropolis_risers(&w.g, field, [zombie].into_iter()), None, "the undead do not");
    let away = w.g.map.plot_ids().find(|&q| w.g.map.plots[q].owner.is_none() && !w.g.plot_is_water(q)).unwrap();
    assert_eq!(nc::necropolis_risers(&w.g, away, [warrior].into_iter()), None, "nor anyone off its land");
    // Where an enemy stands they rise in its nearest city, their moves spent.
    let before = w.units_of(np, "UNIT_PYRE_ZOMBIE").len();
    nc::necropolis_rise(&mut w.g, np, field, 2);
    let risen: Vec<UnitId> = w.units_of(np, "UNIT_PYRE_ZOMBIE").into_iter().filter(|&u| w.g.unit_plot(u) == city).collect();
    assert_eq!(w.units_of(np, "UNIT_PYRE_ZOMBIE").len(), before + 2);
    assert!(risen.len() >= 2 && risen.iter().filter(|&&u| !w.g.unit_can_move(u)).count() >= 2, "in the city, without moves");

    // A battle on its land: three Hill Giants of the Necropolis's attack the nearly dead Warrior.
    w.g.unit_set_damage(warrior, d.defines.max_hit_points - 1, None);
    let giant = d.t::<UnitType>("UNIT_CLAN_GIANT");
    let giants: Vec<UnitId> = (0..3).map(|_| w.g.player_init_unit(np, giant, cx, cy, None, None)).collect();
    let grp = w.g.units[giants[0]].group.unwrap();
    for &u in &giants[1..] {
        w.g.unit_join_group(u, Some(grp), true);
    }
    let on_field = |w: &World| w.units_of(np, "UNIT_PYRE_ZOMBIE").into_iter().filter(|&u| w.g.unit_plot(u) == field).count();
    let before = on_field(&w);
    w.g.group_attack(grp, fx, fy, MOVE_DIRECT_ATTACK);
    if !w.g.units.contains(warrior) || w.g.units[warrior].death_delay {
        assert_eq!(on_field(&w), before + 1, "the Warrior rises on the field its killers hold");
    }
}

// ---------------------------------------------------------------------------------------------
// Wake the Hill Clans.

#[test]
fn the_hill_clans_wake_on_hills_near_the_capital_and_their_hills_give_production() {
    let mut w = world();
    let d = w.g.d;
    w.city(w.p0, &[]);
    for q in w.g.map.plot_ids() {
        if w.g.plot_is_hills(q) {
            w.g.plot_set_plot_type(q, PlotType::PLOT_LAND, true);
        }
    }
    w.card(w.p0, "WAKE_THE_HILL_CLANS");
    let spell = w.spell("SPELL_WAKE_THE_HILL_CLANS");
    assert!(!w.g.unit_can_cast(w.caster(w.p0), spell, false), "no hills, no giants");
    let block = w.block(5, 5, &[]);
    for &q in &block[..5] {
        w.g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
    }
    assert!(nc::hill_clan_sites(&w.g, w.p0).is_none(), "five hills are not enough");
    for &q in &block[5..] {
        w.g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
    }
    let sites = nc::hill_clan_sites(&w.g, w.p0).expect("the clans' hills");
    let hill = *block.iter().find(|&&q| w.dist(sites[0], q) == 1 && !sites.contains(&q)).expect("a hill next to the first city");
    let production = |w: &World| w.g.plot_calculate_yield(hill, YieldType::YIELD_PRODUCTION);
    let before = production(&w);
    let np = w.cast(w.p0, "SPELL_WAKE_THE_HILL_CLANS");

    assert_eq!(w.civ(np), "CIVILIZATION_HILL_CLANS");
    let cities = w.g.players[np].cities.clone();
    assert_eq!(cities.len(), 2);
    for &c in &cities {
        let plot = w.g.city_plot(c);
        assert!(block.contains(&plot), "on the clans' hills");
        assert!(w.has_class(c, "BUILDINGCLASS_PALISADE"));
    }
    assert_eq!(w.units_of(np, "UNIT_CLAN_GIANT").len(), 4);
    let thrumm = w.hero(np, "UNIT_THRUMM");
    assert!(d.units[w.g.units[thrumm].unit_type].large);
    assert_eq!((w.stat(thrumm, StatType::Hp), w.stat(thrumm, StatType::Attack), w.stat(thrumm, StatType::Defense)), (100, 100, 100));
    assert!(w.vassal(np, w.p0), "the caster's vassal");
    // +1 production on its hills.
    assert_eq!(w.g.map.plots[hill].owner, Some(np));
    assert_eq!(production(&w), before + 1);
    // It alone trains Hill Giants, at 90 hammers.
    let giant = d.t::<UnitType>("UNIT_CLAN_GIANT");
    assert_eq!(d.units[giant].production_cost, 90);
    assert!(w.g.player_can_train(np, giant, false, false, false));
    let class = d.t::<UnitClassType>("UNITCLASS_HILL_GIANT");
    let ours = d.civ_unit(w.g.player_get_civilization_type(w.p0).unwrap(), class).unwrap();
    assert!(!w.g.player_can_train(w.p0, ours, false, false, false), "the wild Hill Giant is nobody's to train");
}

// ---------------------------------------------------------------------------------------------
// The Usurper's Crown.

#[test]
fn the_usurpers_crown_splits_the_farthest_third_of_a_large_civilization() {
    let mut w = world();
    let d = w.g.d;
    let mut taken = Vec::new();
    for _ in 0..7 {
        let c = w.city(w.p1, &taken);
        taken.push(w.g.city_plot(c));
    }
    let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
    w.g.team_meet(t0, t1, false);
    w.card(w.p0, "USURPERS_CROWN");
    let spell = w.spell("SPELL_USURPERS_CROWN");
    let u = w.caster(w.p0);
    assert!(w.g.unit_spell_targets(u, spell).is_empty(), "seven cities are too few");
    for _ in 0..2 {
        let c = w.city(w.p1, &taken);
        taken.push(w.g.city_plot(c));
    }
    assert_eq!(w.g.players[w.p1].cities.len(), 9);
    let target = SpellTarget::Player(w.p1);
    assert_eq!(w.g.unit_spell_targets(u, spell), vec![target]);
    let seceding = nc::usurper_cities(&w.g, w.p1);
    assert_eq!(seceding.len(), 3, "a third of nine");
    let capital = w.g.player_get_capital_city(w.p1).unwrap();
    let cap = w.g.city_plot(capital);
    let plots: Vec<PlotIdx> = seceding.iter().map(|&c| w.g.city_plot(c)).collect();
    let kept: Vec<PlotIdx> = w.g.players[w.p1].cities.iter().map(|&c| w.g.city_plot(c)).filter(|q| !plots.contains(q)).collect();
    assert!(plots.iter().all(|&s| kept.iter().all(|&k| w.dist(s, cap) >= w.dist(k, cap))), "the farthest from the capital");
    // A garrison in one of them.
    let (gx, gy) = w.g.map.xy(plots[1]);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    w.g.player_init_unit(w.p1, warrior, gx, gy, None, None);
    let hero_unit = nc::usurper_unit(&w.g, w.p1).expect("a melee unit");
    assert_eq!(d.units[hero_unit].unit_combat_type, d.ty::<UnitCombatType>("UNITCOMBAT_MELEE"));
    let np = world::next_player(&w.g);
    assert!(w.g.unit_can_cast_at(u, spell, target));
    w.g.unit_cast_at(u, spell, target);

    assert!(w.g.players[np].alive);
    assert_eq!(w.g.player_get_civilization_type(np), w.g.player_get_civilization_type(w.p1), "of its parent's civilization");
    assert_eq!(w.g.player_get_leader_type(np), Some(d.t::<LeaderHeadType>("LEADER_USURPER")));
    assert!(w.g.player_get_civilization_description(np).ends_with("Usurpers"));
    for &q in &plots {
        assert_eq!(w.g.map.plots[q].plot_city.map(|c| w.g.cities[c].owner), Some(np), "the far cities secede");
    }
    assert_eq!(w.g.players[w.p1].cities.len(), 6);
    assert!(w.g.map.plots[plots[1]].units.iter().any(|&v| w.g.units[v].owner == np && w.g.units[v].unit_type == warrior), "with their garrisons");
    let usurper: Vec<UnitId> = w.g.players[np].units.iter().copied().filter(|&v| w.has(v, "PROMOTION_HERO")).collect();
    assert_eq!(usurper.len(), 1, "the Usurper");
    assert_eq!(w.g.units[usurper[0]].unit_type, hero_unit);
    assert_eq!(w.g.players[np].parent, Some(w.p1));
    assert_eq!(w.g.players[np].alignment, w.g.players[w.p1].alignment);
    assert_eq!(w.g.players[np].ai_attitude_extra[w.p0], nc::ATTITUDE);
    assert_eq!(w.g.players[np].ai_attitude_extra[w.p1], nc::USURPER_GRUDGE);
    assert!(!w.vassal(np, w.p0) && !w.vassal(np, w.p1));
    let nt = w.g.players[np].team;
    assert!(!w.g.teams[nt].at_war[t1] && !w.g.teams[nt].at_war[t0], "no war is forced");
}

// ---------------------------------------------------------------------------------------------
// Oath of Fealty.

#[test]
fn the_oath_of_fealty_makes_a_weak_enemy_a_vassal() {
    let mut w = world();
    let c0 = w.city(w.p0, &[]);
    let taken = [w.g.city_plot(c0)];
    w.city(w.p1, &taken);
    let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
    w.g.team_meet(t0, t1, false);
    w.card(w.p0, "OATH_OF_FEALTY");
    let spell = w.spell("SPELL_OATH_OF_FEALTY");
    let u = w.caster(w.p0);
    w.g.players[w.p0].power = 300;
    w.g.players[w.p1].power = 100;
    assert!(w.g.unit_spell_targets(u, spell).is_empty(), "only at war");
    w.g.team_declare_war(t0, t1, false, None);
    w.g.players[w.p1].power = 101;
    assert!(w.g.unit_spell_targets(u, spell).is_empty(), "a third of our power or less");
    w.g.players[w.p1].power = 100;
    let target = SpellTarget::Player(w.p1);
    assert_eq!(w.g.unit_spell_targets(u, spell), vec![target]);
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
    assert!(w.g.unit_spell_targets(u, spell).is_empty(), "not with No Vassal States");
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = false;
    // Nor where the war cannot end (the entity audit, F1945).
    let fixed = GameOptionType::GAMEOPTION_NO_CHANGING_WAR_PEACE;
    w.g.setup.options[fixed] = true;
    assert!(w.g.unit_spell_targets(u, spell).is_empty(), "not with Permanent War or Peace");
    w.g.setup.options[fixed] = false;
    assert!(w.g.unit_can_cast_at(u, spell, target));
    w.g.unit_cast_at(u, spell, target);
    assert!(w.g.teams[t1].vassal[t0] && w.g.teams[t1].capitulated, "it capitulates");
    assert!(!w.g.teams[t0].at_war[t1] && !w.g.teams[t1].at_war[t0], "the war ends");
    assert!(!w.g.unit_can_cast_at(u, spell, target), "once");
}

/// The chain behind a crash (seed 2, turn 468): the Hill Clans, born without vassal states, with a
/// defensive pact with their founder; a war on the founder that brings the clans in by the pact;
/// the Oath of Fealty making the clans the vassal of the founder's enemy, so that they join its war
/// on their old pact partner; then a Hill Giant trained in a clan city. The pact was recorded in no
/// deal, so it outlived the clans' first war, had them declare war on themselves when they joined
/// the second, and the new giant took its own city from under `city_pop_order`.
#[test]
fn a_born_civilizations_pact_ends_with_its_wars_and_never_turns_it_on_itself() {
    let mut w = world();
    let d = w.g.d;
    let c0 = w.city(w.p0, &[]);
    let taken = [w.g.city_plot(c0)];
    w.city(w.p1, &taken);
    let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
    w.g.team_meet(t0, t1, false);
    for q in w.g.map.plot_ids() {
        if w.g.plot_is_hills(q) {
            w.g.plot_set_plot_type(q, PlotType::PLOT_LAND, true);
        }
    }
    let avoid = w.margin(&w.g.players[w.p1].cities.iter().map(|&c| w.g.city_plot(c)).collect::<Vec<_>>());
    for q in w.block(5, 5, &avoid) {
        w.g.plot_set_plot_type(q, PlotType::PLOT_HILLS, true);
    }
    w.card(w.p0, "WAKE_THE_HILL_CLANS");
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
    let np = w.cast(w.p0, "SPELL_WAKE_THE_HILL_CLANS");
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = false;
    let nt = w.g.players[np].team;
    assert!(!w.vassal(np, w.p0), "no vassal states: a pact instead");
    assert!(w.g.teams[nt].defensive_pact[t0] && w.g.teams[t0].defensive_pact[nt]);
    assert!(w.g.teams[nt].open_borders[t0] && w.g.teams[t0].open_borders[nt]);
    let pact_deal = |g: &Game| {
        g.deals.ids().into_iter().any(|x| {
            let (a, b) = (g.players[g.deals[x].first_player].team, g.players[g.deals[x].second_player].team);
            [a, b].contains(&nt) && [a, b].contains(&t0) && g.deals[x].first_trades.iter().any(|t| t.item_type == TradeableItem::TRADE_DEFENSIVE_PACT)
        })
    };
    assert!(pact_deal(&w.g), "a deal records the pact");
    w.g.team_meet(nt, t1, false);

    // Player 1 declares war on the founder: the pact brings the clans in, and stays in force (a
    // war ends only the declarer's pacts, ffh_core::casus_belli).
    w.g.team_declare_war(t1, t0, false, None);
    assert!(w.g.at_war(nt, t1), "the pact brings the clans in");
    assert!(w.g.teams[nt].defensive_pact[t0] && w.g.teams[t0].defensive_pact[nt], "the pact holds");
    assert!(pact_deal(&w.g));

    // The Oath of Fealty: the clans become player 1's vassal and join its war on their founder.
    w.card(w.p1, "OATH_OF_FEALTY");
    w.g.players[w.p1].power = 1000;
    w.g.players[np].power = 1;
    let (u, spell, target) = (w.caster(w.p1), w.spell("SPELL_OATH_OF_FEALTY"), SpellTarget::Player(np));
    assert!(w.g.unit_can_cast_at(u, spell, target));
    w.g.unit_cast_at(u, spell, target);
    assert!(w.vassal(np, w.p1));
    assert!(w.g.at_war(nt, t0), "the vassal joins its master's war");
    for t in w.g.team_ids() {
        assert!(!w.g.teams[t].at_war[t], "no team is at war with itself");
    }
    // A clan city completes a Hill Giant: the giant stands in it, and the city is the clans'.
    let c = w.g.players[np].cities[0];
    let giant = d.t::<UnitType>("UNIT_CLAN_GIANT");
    w.g.city_push_order(c, OrderType::ORDER_TRAIN, giant.i(), -1, false, false, true, true);
    w.g.cities[c].unit_production[giant] = w.g.city_production_needed_unit(c, giant);
    let before = w.units_of(np, "UNIT_CLAN_GIANT").len();
    w.g.city_pop_order(c, 0, true, false);
    assert!(w.g.cities.contains(c) && w.g.cities[c].owner == np, "the city stands");
    let giants = w.units_of(np, "UNIT_CLAN_GIANT");
    assert_eq!(giants.len(), before + 1);
    assert!(giants.iter().any(|&g| w.g.unit_plot(g) == w.g.city_plot(c)));
}

/// `city_pop_order` when completing the order removes the city: a team at war with itself (the
/// state the chain above left; `at_war` asserts against it in debug builds, so this runs in release
/// only, as the gate's tests do) has its new unit take the city it was trained in. The unit stays
/// built, the order ends with the city, and the city on the plot is its owner's.
#[cfg(not(debug_assertions))]
#[test]
fn completing_an_order_that_removes_its_city_ends_cleanly() {
    let mut w = world();
    let c = w.city(w.p0, &[]);
    w.g.city_set_population(c, 3); // (not razed when taken)
    let plot = w.g.city_plot(c);
    let t0 = w.g.players[w.p0].team;
    let warrior = w.g.d.t::<UnitType>("UNIT_WARRIOR");
    w.g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, true, true);
    w.g.cities[c].unit_production[warrior] = w.g.city_production_needed_unit(c, warrior);
    let before = w.units_of(w.p0, "UNIT_WARRIOR").len();
    w.g.teams[t0].at_war[t0] = true;
    w.g.city_pop_order(c, 0, true, false);
    w.g.teams[t0].at_war[t0] = false;
    assert!(!w.g.cities.contains(c), "the new unit took the city");
    assert_eq!(w.units_of(w.p0, "UNIT_WARRIOR").len(), before + 1, "the unit stays built");
    let now = w.g.map.plots[plot].plot_city.expect("a city on the plot");
    assert_eq!(w.g.cities[now].owner, w.p0);
}

// ---------------------------------------------------------------------------------------------
// Call the Aifon.

#[test]
fn the_aifon_found_two_coastal_cities_and_walk_on_water() {
    let mut w = world();
    let d = w.g.d;
    w.card(w.p0, "CALL_THE_AIFON");
    // A sea of their own (the duel map is nearly all land): a 6 x 6 ocean.
    let sea = w.block(6, 6, &[]);
    for &q in &sea {
        w.g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, true);
    }
    let ocean = d.defines.min_water_size_for_ocean;
    let np = w.cast(w.p0, "SPELL_CALL_THE_AIFON");
    assert_eq!(w.civ(np), "CIVILIZATION_AIFON");
    let cities = w.g.players[np].cities.clone();
    assert_eq!(cities.len(), 2);
    for &c in &cities {
        assert!(w.g.plot_is_coastal_land(w.g.city_plot(c), ocean), "on the coast of an ocean");
    }
    assert_eq!(w.units_of(np, "UNIT_AXEMAN").len(), 4);
    assert_eq!(w.units_of(np, "UNIT_ARCHER").len(), 2);
    let mother = w.hero(np, "UNIT_DEEP_MOTHER");
    assert_eq!(w.g.unit_get_domain_type(mother), DomainType::DOMAIN_SEA, "a Kraken");
    assert!(w.vassal(np, w.p0));
    // Its land units walk on water.
    for u in w.g.players[np].units.clone() {
        if w.g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND {
            assert!(w.has(u, "PROMOTION_WATER_WALKING"));
        }
    }
    let axe = w.units_of(np, "UNIT_AXEMAN")[0];
    let (ax, ay) = (w.g.units[axe].x, w.g.units[axe].y);
    let water = (0..9).filter_map(|i| w.g.map.plot_xy(ax + i % 3 - 1, ay + i / 3 - 1)).find(|&q| w.g.plot_is_water(q)).expect("water beside the coastal city");
    assert!(w.g.unit_can_move_into(axe, water, false, false, false), "an Axeman steps onto the water");
}

// ---------------------------------------------------------------------------------------------
// A04 The Scaled Kingdom.

#[test]
fn the_scaled_kingdom_rises_in_the_jungle_or_marsh_near_its_site() {
    let mut w = world();
    let d = w.g.d;
    let capital = w.city(w.p0, &[]);
    let (marsh, grass) = (d.t::<TerrainType>("TERRAIN_MARSH"), d.t::<TerrainType>("TERRAIN_GRASS"));
    let shallows = d.t::<TerrainType>("TERRAIN_SHALLOWS");
    let jungle = d.t::<FeatureType>("FEATURE_JUNGLE");
    for q in w.g.map.plot_ids() {
        if w.g.map.plots[q].feature_type == Some(jungle) {
            w.g.plot_set_feature_type(q, None);
        }
        if w.g.map.plots[q].terrain_type.is_some_and(|t| t == marsh || t == shallows) {
            w.g.plot_set_terrain_type(q, grass, true);
        }
    }
    let region = w.block(7, 5, &w.margin(&[w.g.city_plot(capital)]));
    for &q in &region {
        w.g.plot_set_feature_type(q, None);
        w.g.plot_set_terrain_type(q, marsh, true);
    }
    // Without a swamp it settles the free sites nearest the event's site; with one, the swamp.
    let at = region[0];
    let np = world::next_player(&w.g);
    assert_eq!(nc::fire_scaled_kingdom(&mut w.g, at), Some(np));

    assert!(w.g.players[np].alive);
    assert_eq!(w.civ(np), "CIVILIZATION_SCALED_KINGDOM");
    let cities = w.g.players[np].cities.clone();
    assert_eq!(cities.len(), nc::SCALED_CITIES);
    for &c in &cities {
        assert!(region.contains(&w.g.city_plot(c)), "in the marsh");
        assert!(w.has_class(c, "BUILDINGCLASS_PALISADE"));
    }
    assert!(w.g.second_sun(np));
    for (i, &c) in cities.iter().enumerate() {
        let b = d.t::<BuildingType>(ffh_core::ffh::cards::armageddon_civs::PYRAMIDS[i]);
        assert_eq!(w.g.city_num_building(c, b), 1);
        assert!(w.g.city_guard_muster_change(c) >= 50);
    }
    assert_eq!(w.units_of(np, "UNIT_LIZARDMAN_RANGER").len(), 3);
    assert_eq!(w.units_of(np, "UNIT_MEDJAY").len(), 6);
    assert_eq!(w.units_of(np, "UNIT_SOLAR_PRIEST").len(), 3);
    let priest = w.units_of(np, "UNIT_SOLAR_PRIEST")[0];
    assert_eq!(w.g.unit_innate_spell(priest), Some(w.spell("SPELL_SUNBURST")));
    for name in ["UNIT_MEDJAY", "UNIT_SOLAR_PRIEST"] {
        assert!(w.g.city_can_train(cities[0], d.t(name), false, false, false, false), "{name}");
    }
    let king = w.hero(np, "UNIT_SLITHERKING");
    assert_eq!(w.stat(king, StatType::Attack), 90);
    // (Its cities' guards, docs/SIEGES.md, never leave them.)
    for u in w.g.players[np].units.clone().into_iter().filter(|&u| !w.g.unit_is_city_guard(u)) {
        assert!(w.has(u, "PROMOTION_SCALED_NATIVE"), "jungle and marsh natives");
        assert!(w.g.unit_is_terrain_double_move(u, marsh) && w.g.unit_is_feature_double_move(u, jungle));
        assert!(w.g.unit_terrain_defense_modifier(u, marsh) >= 50 && w.g.unit_feature_defense_modifier(u, jungle) >= 50);
    }
    // No founder: nobody's vassal or child; it knows what its Rangers need.
    assert_eq!(w.g.players[np].parent, None);
    assert!(w.g.player_ids().all(|p| p == np || !w.vassal(np, p)));
    let nt = w.g.players[np].team;
    assert!(w.g.team_is_has_tech(nt, Some(d.t::<TechType>("TECH_ANIMAL_HANDLING"))));
    // -2 toward its neighbours.
    for p in [w.p0, w.p1] {
        let near = cities.iter().any(|&c| world::within_range_of_borders(&w.g, p, w.g.city_plot(c), nc::SCALED_NEIGHBOUR_RANGE));
        assert_eq!(w.g.players[np].ai_attitude_extra[p], if near { nc::SCALED_NEIGHBOUR_ATTITUDE } else { 0 });
    }
    // Its lizardmen are the Clan of Embers' units too.
    let ranger = d.t::<UnitClassType>("UNITCLASS_RANGER");
    let clan = d.t::<CivilizationType>("CIVILIZATION_CLAN_OF_EMBERS");
    let kingdom = w.g.player_get_civilization_type(np).unwrap();
    assert_eq!(d.civ_unit(kingdom, ranger), d.civ_unit(clan, ranger));
}

#[test]
fn a_civilization_without_a_founder_knows_the_worlds_techs() {
    let mut w = world();
    let d = w.g.d;
    let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
    let known: Vec<TechType> = world::world_techs(&w.g);
    // Of two civilizations, a tech one knows is the world's; one neither knows is not.
    let fresh = d.techs.keys().find(|&t| d.techs[t].card.is_none() && !w.g.team_is_has_tech(t0, Some(t)) && !w.g.team_is_has_tech(t1, Some(t))).unwrap();
    assert!(!known.contains(&fresh));
    w.g.team_set_has_tech(t1, fresh, true, Some(w.p1), false, false);
    assert!(world::world_techs(&w.g).contains(&fresh));
    // Never a card.
    let card = d.t::<TechType>("TECH_CARD_USURPERS_CROWN");
    w.g.team_set_has_tech(t0, card, true, Some(w.p0), false, false);
    w.g.team_set_has_tech(t1, card, true, Some(w.p1), false, false);
    assert!(!world::world_techs(&w.g).contains(&card));
}

// ---------------------------------------------------------------------------------------------
// A06 The Brood.

#[test]
fn the_brood_hatches_beside_its_site() {
    let mut w = world();
    let d = w.g.d;
    let at = w.block(1, 1, &[])[0];
    let site = nc::nearest_free_sites(&w.g, at, 1).first().copied();
    let np = world::next_player(&w.g);
    assert_eq!(nc::fire_brood(&mut w.g, at), Some(np));

    assert!(w.g.players[np].alive);
    assert_eq!(w.civ(np), "CIVILIZATION_BROOD");
    let cities = w.g.players[np].cities.clone();
    assert_eq!(cities.len(), 1, "one city");
    assert_eq!(Some(w.g.city_plot(cities[0])), site, "on the free site nearest the event's");
    assert_eq!(w.units_of(np, "UNIT_BROOD_SPIDER").len(), nc::BROOD_SPIDERS);
    assert_eq!(w.units_of(np, "UNIT_SEAMSTRESS").len(), 2);
    assert_eq!(w.units_of(np, "UNIT_BLACK_WIDOW").len(), 1);
    assert_eq!(w.units_of(np, "UNIT_CARAVAN").len(), 2);
    assert!(w.g.city_has_bonus(cities[0], d.t("BONUS_SILK")));
    assert_eq!(w.g.silk_customers(np), 0);
    for name in ["UNIT_SEAMSTRESS", "UNIT_BLACK_WIDOW"] {
        assert!(w.g.city_can_train(cities[0], d.t(name), false, false, false, false), "{name}");
    }
    let queen = w.hero(np, "UNIT_SPIDER_QUEEN");
    assert!(d.units[w.g.units[queen].unit_type].large);
    assert_eq!((w.stat(queen, StatType::Hp), w.stat(queen, StatType::Attack)), (80, 90));
    assert!(w.g.units[queen].damage_type_attack[DamageType::DAMAGE_POISON] > 0, "poisoned hits");
    // The Brood trains Giant Spiders at 60 hammers; nobody else trains them.
    let spider = d.t::<UnitType>("UNIT_BROOD_SPIDER");
    assert_eq!(d.units[spider].production_cost, 60);
    assert!(w.g.player_can_train(np, spider, false, false, false));
    let class = d.t::<UnitClassType>("UNITCLASS_GIANT_SPIDER");
    let wild = d.civ_unit(w.g.player_get_civilization_type(w.p0).unwrap(), class).unwrap();
    assert!(!w.g.player_can_train(w.p0, wild, false, false, false));
    assert_eq!(w.g.players[np].parent, None);
}

// ---------------------------------------------------------------------------------------------
// A22 The Falling of the Wings: the Scorched Host.

impl World {
    /// Fires The Falling of the Wings beside player 0's city: the Scorched Host's player.
    fn scorched(&mut self) -> PlayerId {
        let at = self.g.players[self.p0].cities.first().map_or(PlotIdx(0), |&c| self.g.city_plot(c));
        let np = world::next_player(&self.g);
        let sariel = nc::fire_scorched_host(&mut self.g, at).expect("it descends");
        assert_eq!(self.g.units[sariel].owner, np);
        assert!(self.g.players[np].alive);
        assert_eq!(self.civ(np), "CIVILIZATION_SCORCHED_HOST");
        np
    }

    /// The Infernals arrive (the Armageddon counter's); their player.
    fn infernals(&mut self) -> PlayerId {
        let np = world::next_player(&self.g);
        self.g.armageddon_summon_hyborem();
        assert!(self.g.players[np].alive, "the Infernals arrive");
        assert_eq!(self.civ(np), "CIVILIZATION_INFERNAL");
        np
    }
}

#[test]
fn the_scorched_host_descends_on_the_free_site_nearest_its_own() {
    let mut w = world();
    let d = w.g.d;
    let c0 = w.city(w.p0, &[]);
    let site = nc::nearest_free_sites(&w.g, w.g.city_plot(c0), 1)[0];
    // Sariel raises the counter by himself, then the card adds its 5 points to what it shows.
    let limit = w.g.global_counter_limit;
    let with_sariel = w.g.global_counter + d.units[d.t::<UnitType>("UNIT_SARIEL")].modify_global_counter;
    let points = with_sariel * 100 / limit + nc::SCORCHED_ARRIVAL_COUNTER;
    let np = w.scorched();

    assert_eq!(w.g.player_get_leader_type(np), Some(d.t::<LeaderHeadType>("LEADER_SARIEL")));
    assert_eq!(w.g.players[np].alignment, Some(AlignmentType::ALIGNMENT_EVIL));
    assert_eq!(w.g.global_counter, (points * limit + 99) / 100, "+5 Armageddon counter, and Sariel's own 5");
    // A walled capital with an arsenal, an armory and normal food growth.
    assert_eq!(w.g.players[np].cities.len(), 1);
    let cap = w.g.players[np].cities[0];
    assert_eq!(w.g.city_plot(cap), site);
    assert_eq!(w.g.cities[cap].population, nc::SCORCHED_CAPITAL_POP);
    assert!(w.has_class(cap, "BUILDINGCLASS_WALLS"));
    assert!(w.has_class(cap, "BUILDINGCLASS_PALACE"));
    let arsenal = d.t::<BuildingType>("BUILDING_PALACE_SCORCHED_HOST");
    assert_eq!(w.g.city_num_active_building(cap, arsenal), 1);
    assert_eq!(d.buildings[arsenal].yield_change[YieldType::YIELD_FOOD.idx()], 4);
    assert!(!w.g.players[np].ignore_food, "not Fallow");
    assert!(!w.has_class(cap, "BUILDINGCLASS_DEMONIC_CITIZENS"));

    // Meteor impact: passable adjacent non-city land ignites into Flames.
    let flames = d.t::<FeatureType>("FEATURE_FLAMES");
    let (sx, sy) = w.g.map.xy(site);
    let lit = (-1..=1)
        .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
        .filter(|&(dx, dy)| dx != 0 || dy != 0)
        .filter_map(|(dx, dy)| w.g.plot_xy(sx, sy, dx, dy))
        .any(|q| w.g.map.plots[q].feature_type == Some(flames));
    assert!(lit, "arrival ignites Flames around the capital");

    // Starting army, hero, traits, and Bhall's Brand promotion.
    let hero = w.hero(np, "UNIT_SARIEL");
    assert_eq!(w.g.unit_plot(hero), site);
    assert!(w.has(hero, "PROMOTION_FLYING") && w.has(hero, "PROMOTION_DEMON") && w.has(hero, "PROMOTION_FIRE2"));
    // A fighter: he cleaves with his attack, and casts his Fireball once, as the battle opens.
    let rows = w.g.unit_engage_rows(hero);
    assert!(rows.iter().all(|r| r.kind == ActionKind::Strike), "{rows:?}");
    assert_eq!(w.g.unit_innate_spell(hero), Some(d.t::<SpellType>("SPELL_FIREBALL")));
    for (unit, n) in [
        ("UNIT_CINDER_ANGEL", 2), ("UNIT_NATIONAL_GUARD", 3), ("UNIT_FUSILIER", 3), ("UNIT_GRENADIER", 1),
        ("UNIT_VOLTIGEUR", 1), ("UNIT_PEOPLES_CANNON", 2), ("UNIT_SETTLER", 1), ("UNIT_WORKER", 2),
    ] {
        let units = w.units_of(np, unit);
        assert_eq!(units.len(), n, "{unit}");
        assert!(units.iter().all(|&u| w.g.unit_plot(u) == site), "{unit} at capital");
    }
    assert_eq!(w.g.city_guard_type(cap), d.t::<UnitType>("UNIT_CITIZEN_GUARD"));
    assert!(w.has_class(cap, "BUILDINGCLASS_SIEGE_WORKSHOP"));
    assert!(w.g.city_has_bonus(cap, d.t("BONUS_GUNPOWDER")));
    for name in ["UNIT_SARIEL", "UNIT_CINDER_ANGEL"] {
        let u = w.units_of(np, name)[0];
        assert!(w.has(u, "PROMOTION_SCORCHED_WING") && w.has(u, "PROMOTION_DEMON"));
        assert_eq!(w.g.unit_get_damage_type_resist(u, DamageType::DAMAGE_FIRE), 100);
    }
    for name in ["UNIT_NATIONAL_GUARD", "UNIT_FUSILIER", "UNIT_GRENADIER", "UNIT_VOLTIGEUR", "UNIT_PEOPLES_CANNON"] {
        let u = w.units_of(np, name)[0];
        assert!(!w.has(u, "PROMOTION_DEMON") && !w.has(u, "PROMOTION_SCORCHED_WING"));
        if name != "UNIT_PEOPLES_CANNON" {
            assert_eq!(w.g.unit_get_damage_type_resist(u, DamageType::DAMAGE_FIRE), 50);
        }
        let ty = d.t::<UnitType>(name);
        assert!(w.g.armory_trains(cap, ty));
        assert!(w.g.city_can_train(cap, ty, false, false, false, false), "{name} trainable at birth");
        assert!(w.g.city_production_experience(cap, Some(ty)) >= 2);
        assert!(w.g.city_production_modifier_unit(cap, ty) >= 75);
        assert!(!w.g.player_can_train(w.p0, ty, false, false, false));
    }
    let grenadier = w.units_of(np, "UNIT_GRENADIER")[0];
    assert_eq!(w.g.unit_innate_spell(grenadier), Some(w.spell("SPELL_GRENADIER_BOMB")));
    let fusilier = w.units_of(np, "UNIT_FUSILIER")[0];
    let veteran = d.t::<UnitType>("UNIT_OLD_GUARD");
    // A hero normally fights alone. This one arrives with an actual firing line,
    // respecting the world's current squad capacity.
    w.g.player_army_sync(np);
    let file = w.g.units[hero].squad.unwrap();
    assert_eq!(w.g.units[fusilier].squad, Some(file));
    assert_eq!(w.g.units[fusilier].squad_cell, 4);
    assert_eq!(w.g.unit_engage_best_row(fusilier), 1);
    assert_eq!(w.g.unit_engage_kind(fusilier), ActionKind::Shoot);
    assert_eq!(d.engage_row_order(veteran)[0], 1);
    assert_eq!(d.engage_best_row(veteran), 1);
    assert!(!w.g.city_can_train(cap, veteran, false, false, false, false));
    assert!(!w.g.unit_can_upgrade(fusilier, Some(veteran), false));
    let volunteer = w.units_of(np, "UNIT_NATIONAL_GUARD")[0];
    assert!(w.g.unit_engage_rows(volunteer).iter().all(|r| r.kind == ActionKind::Shoot));
    if w.g.player_squad_places(np) >= 4 {
        assert_eq!(w.g.units[volunteer].squad, Some(file));
        assert_eq!(w.g.units[volunteer].squad_cell, 7);
    }
    // A city can recruit a regular immediately. The volunteers serve before they
    // transfer into the line, even if the treasury could pay for every upgrade.
    let regular = Some(d.t::<UnitType>("UNIT_FUSILIER"));
    for level in [1, 2] {
        w.g.units[volunteer].level = level;
        assert_eq!(
            w.g.unit_upgrade_refusal(volunteer, regular, false),
            Some(ffh_core::unit::order_refusal::UpgradeRefusal::Level(3))
        );
    }
    w.g.units[volunteer].level = 3;
    assert!(w.g.unit_can_upgrade(volunteer, regular, false));
    w.g.units[volunteer].level = 4;
    assert!(!w.g.unit_can_upgrade(volunteer, Some(veteran), false));
    w.g.units[fusilier].level = 4;
    assert!(w.g.unit_can_upgrade(fusilier, Some(veteran), false));
    assert!(w.g.players[np].gold >= nc::SCORCHED_GOLD);
    for t in ["TRAIT_ICONOCLAST", "TRAIT_CHARISMATIC"] {
        assert!(w.g.players[np].traits[d.t::<TraitType>(t)], "{t}");
    }
    assert!(w.g.players[np].agnostic, "Iconoclast is agnostic");
    assert_eq!(w.g.players[np].pillaging_gold, 100, "double pillaging gold");
    assert_eq!(w.g.players[np].upgrade_cost_modifier, -50, "half upgrade cost");

    // Cinder Angels cannot train Ashen Seraphs directly, and ascend to Ashen Seraphs at level 4.
    let cinder = w.units_of(np, "UNIT_CINDER_ANGEL")[0];
    let seraph = d.t::<UnitType>("UNIT_ASHEN_SERAPH");
    assert!(!w.g.city_can_train(cap, seraph, false, false, false, false), "Ashen Seraph is upgrade-only");
    assert!(!w.g.unit_can_upgrade(cinder, Some(seraph), false), "needs level 4");
    w.g.units[cinder].level = 4;
    w.g.players[np].gold = 500;
    assert!(w.g.unit_can_upgrade(cinder, Some(seraph), false), "level 4 Cinder Angel ascends to Ashen Seraph");
    let civ = w.g.player_get_civilization_type(np).unwrap();
    assert!(!d.civilizations[civ].playable && !d.civilizations[civ].ai_playable, "no game starts with it");
    assert_eq!(w.g.players[np].parent, None);
}

#[test]
fn the_scorched_host_feuds_with_infernals_and_mercurians_without_splitting_manes() {
    // Scorched Host first, then the Infernals.
    let mut w = world();
    let c0 = w.city(w.p0, &[]);
    w.city(w.p1, &[w.g.city_plot(c0)]);
    let host = w.scorched();
    let infernals = w.infernals();
    assert_eq!(w.g.players[host].ai_attitude_extra[infernals], nc::SCORCHED_INFERNAL_ATTITUDE);
    assert_eq!(w.g.players[infernals].ai_attitude_extra[host], nc::SCORCHED_INFERNAL_ATTITUDE);
    assert!(!w.g.at_war(w.g.players[host].team, w.g.players[infernals].team), "no war is forced");

    // The Infernals first, then Scorched Host; plus Mercurian Gate grudge and Good attitude.
    let mut w = world();
    let d = w.g.d;
    let c0 = w.city(w.p0, &[]);
    w.city(w.p1, &[w.g.city_plot(c0)]);
    let infernals = w.infernals();
    let host = w.scorched();
    assert_eq!(w.g.players[host].ai_attitude_extra[infernals], nc::SCORCHED_INFERNAL_ATTITUDE);
    assert_eq!(w.g.players[infernals].ai_attitude_extra[host], nc::SCORCHED_INFERNAL_ATTITUDE);
    assert_eq!(w.g.players[host].alignment_attitude[AlignmentType::ALIGNMENT_GOOD], nc::SCORCHED_GOOD_ATTITUDE);

    // Mercurians arriving after the Scorched Host also get the mutual -6 grudge.
    let mercurian_gate = d.t::<BuildingType>("BUILDING_MERCURIAN_GATE");
    let merc = world::next_player(&w.g);
    w.g.city_set_num_real_building(c0, mercurian_gate, 1);
    w.g.ev_building_built(c0, mercurian_gate);
    assert_eq!(w.civ(merc), "CIVILIZATION_MERCURIANS");
    assert_eq!(w.g.players[host].ai_attitude_extra[merc], nc::SCORCHED_MERCURIAN_ATTITUDE);
    assert_eq!(w.g.players[merc].ai_attitude_extra[host], nc::SCORCHED_MERCURIAN_ATTITUDE);

    // Evil dead go solely to the Infernals, never to the Scorched Host.
    let veil = d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
    let at = w.g.city_plot(c0);
    let (x, y) = w.g.map.xy(at);
    let host_manes_before = w.units_of(host, "UNIT_MANES").len();
    for _ in 0..5 {
        let u = w.g.player_init_unit(w.p0, d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
        w.g.units[u].religion = Some(veil);
        w.g.unit_kill(u, false, Some(w.p1));
    }
    assert_eq!(w.units_of(host, "UNIT_MANES").len(), host_manes_before, "Scorched Host receives no Manes");
}

#[test]
fn the_pyre_spawns_cinder_angels_from_razed_cities_and_flames_the_ruins() {
    let mut w = world();
    let d = w.g.d;
    let c0 = w.city(w.p0, &[]);
    let c1 = w.city(w.p1, &[w.g.city_plot(c0)]);
    let host = w.scorched();
    let cap_plot = w.g.city_plot(w.g.players[host].cities[0]);
    let before = w.units_of(host, "UNIT_CINDER_ANGEL").len();

    // Another civilization razing a size-6 city spawns 6 / 3 = 2 Cinder Angels in the Host's capital.
    w.g.city_set_population(c0, 6);
    w.g.player_raze(w.p0, c0);
    assert_eq!(w.units_of(host, "UNIT_CINDER_ANGEL").len(), before + 2, "2 from size-6 city razed by another civ");

    // The Scorched Host razing a size-6 holy city spawns 2 + 1 (razer) + 1 (holy) = 4 Cinder Angels,
    // adds +2 Armageddon counter for the holy city, and ignites Flames on the ruins.
    let target_city = w.city(host, &[w.g.city_plot(c1), cap_plot]);
    w.g.cities[target_city].original_owner = w.p1;
    let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
    w.g.set_holy_city(order, Some(target_city), false);
    w.g.city_set_population(target_city, 6);
    let target_plot = w.g.city_plot(target_city);
    let before2 = w.units_of(host, "UNIT_CINDER_ANGEL").len();
    let ac_before = w.g.get_global_counter();
    assert!(w.g.player_can_raze(host, target_city));
    w.g.player_raze(host, target_city);
    assert_eq!(w.units_of(host, "UNIT_CINDER_ANGEL").len(), before2 + 4, "2 base + 1 razer + 1 holy");
    assert!(w.g.get_global_counter() >= ac_before + nc::SCORCHED_HOLY_PURGE_COUNTER, "+2 AC for razed holy city");
    assert_eq!(w.g.map.plots[target_plot].feature_type, Some(d.t::<FeatureType>("FEATURE_FLAMES")), "ruins burn with Flames");
}

#[test]
fn scorched_host_battle_kills_feed_the_pyre_and_ignite_flames() {
    let mut w = world();
    let d = w.g.d;
    let c0 = w.city(w.p0, &[]);
    w.city(w.p1, &[w.g.city_plot(c0)]);
    let host = w.scorched();
    let (th, t0) = (w.g.players[host].team, w.g.players[w.p0].team);
    w.g.team_meet(th, t0, false);
    w.g.team_declare_war(th, t0, false, None);

    // Two adjacent flat open tiles for a clean field battle.
    let block = w.block(2, 1, &[]);
    let (a, b) = (block[0], block[1]);
    let (ax, ay) = w.g.map.xy(a);
    let (bx, by) = w.g.map.xy(b);
    let sariel = w.hero(host, "UNIT_SARIEL");
    w.g.unit_set_xy(sariel, ax, ay, true);
    w.g.units[sariel].moves = 0;

    // Non-summoned Demon victim (Imp) and summoned Demon victim (duration > 0), both nearly dead
    // so Sariel cleanly wins and slays both in one engagement.
    let imp = w.g.player_init_unit(w.p0, d.t::<UnitType>("UNIT_IMP"), bx, by, None, None);
    let summon = w.g.player_init_unit(w.p0, d.t::<UnitType>("UNIT_IMP"), bx, by, None, None);
    w.g.unit_set_damage(imp, d.defines.max_hit_points - 1, None);
    w.g.unit_set_damage(summon, d.defines.max_hit_points - 1, None);
    w.g.units[summon].duration = 1;
    let before = w.units_of(host, "UNIT_CINDER_ANGEL").len();

    let grp = w.g.units[sariel].group.unwrap();
    w.g.group_attack(grp, bx, by, MOVE_DIRECT_ATTACK);
    assert!(
        (!w.g.units.contains(imp) || w.g.units[imp].death_delay)
            && (!w.g.units.contains(summon) || w.g.units[summon].death_delay),
        "Sariel slew both Imps"
    );
    assert_eq!(w.units_of(host, "UNIT_CINDER_ANGEL").len(), before + 1, "only non-summoned Demon feeds the Pyre");
    assert_eq!(w.g.map.plots[b].feature_type, Some(d.t::<FeatureType>("FEATURE_FLAMES")), "field win ignites Flames");
}

#[test]
fn scorched_host_purges_religions_and_pillage_ignites_flames() {
    let mut w = world();
    let d = w.g.d;
    let c0 = w.city(w.p0, &[]);
    let c1 = w.city(w.p1, &[w.g.city_plot(c0)]);
    let host = w.scorched();

    // Keeping a captured holy city purges all religions once, spawns 1 Cinder Angel, and adds +2 AC.
    let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
    let leaves = d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES");
    w.g.set_holy_city(order, Some(c0), false);
    w.g.set_holy_city(leaves, Some(c1), false);
    w.g.city_set_has_religion(c0, leaves, true, false, false);
    let before = w.units_of(host, "UNIT_CINDER_ANGEL").len();
    let ac_before = w.g.get_global_counter();
    let plot = w.g.city_plot(c0);
    w.g.city_set_population(c0, 5);
    w.g.player_acquire_city(host, c0, true, false, true);
    let c0 = w.g.map.plots[plot].plot_city.unwrap();
    assert_eq!(w.g.cities[c0].owner, host);
    assert!(!w.g.cities[c0].has_religion[order] && !w.g.cities[c0].has_religion[leaves], "every religion purged");
    assert_eq!(w.g.get_holy_city(order), None, "holy city cleared");
    assert_eq!(w.units_of(host, "UNIT_CINDER_ANGEL").len(), before + 1, "+1 Cinder Angel for purged holy city");
    assert!(w.g.get_global_counter() >= ac_before + nc::SCORCHED_HOLY_PURGE_COUNTER, "+2 AC for purged holy city");
    // Running city turn afterward does not double-count.
    w.g.ev_city_do_turn(c0, host);
    assert_eq!(w.units_of(host, "UNIT_CINDER_ANGEL").len(), before + 1, "no double count");

    // Pillaging ignites Flames.
    let block = w.block(1, 1, &[]);
    let plot = block[0];
    let (x, y) = w.g.map.xy(plot);
    let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
    w.g.plot_set_improvement_type(plot, Some(farm));
    let angel = w.units_of(host, "UNIT_CINDER_ANGEL")[0];
    w.g.unit_set_xy(angel, x, y, true);
    w.g.ev_unit_pillage(angel, Some(farm), None, host);
    assert_eq!(w.g.map.plots[plot].feature_type, Some(d.t::<FeatureType>("FEATURE_FLAMES")), "pillage ignites Flames");
}

#[test]
fn the_second_sun_sets_when_a_pyramid_falls_and_returns_on_recovery() {
    let mut w = world();
    let d = w.g.d;
    let home = w.city(w.p0, &[]);
    let at = w.g.city_plot(home);
    let np = nc::fire_scaled_kingdom(&mut w.g, at).unwrap();
    let cities = w.g.players[np].cities.clone();
    let (cap, dusk) = (cities[0], cities[2]);
    let plot = w.g.city_plot(dusk);
    for &c in &cities {
        assert!(!w.g.city_is_auto_raze(c));
        assert!(w.g.cities[c].food >= w.g.city_growth_threshold(c) / 2);
    }
    let priest = w.units_of(np, "UNIT_SOLAR_PRIEST")[0];
    let ty = d.t::<UnitType>("UNIT_MEDJAY");
    let prod = w.g.city_production_modifier_unit(cap, ty);
    let muster = w.g.city_guard_muster_change(home);
    let mirror = w.block(1, 1, &[])[0];
    let slot = w.g.doom_put("DOOM_LONG_NIGHT", 0, mirror);
    w.g.doom_start(slot);
    assert!(w.g.doom_night_strikes(Some(w.p0)));
    assert!(!w.g.doom_night_strikes(Some(np)));
    let food = |g: &Game| g.map.plots[g.city_plot(cap)].yields[YieldType::YIELD_FOOD.idx()];
    let bright = food(&w.g);
    w.g.player_acquire_city(w.p0, dusk, true, false, true);
    let captured = w.g.map.plots[plot].plot_city.unwrap();
    assert!(w.g.holds_pyramid(w.p0, "BUILDING_PYRAMID_DUSK"));
    assert_eq!(w.g.city_guard_muster_change(home), muster + 50);
    assert!(!w.g.second_sun(np));
    assert!(w.g.doom_night_strikes(Some(np)));
    assert_eq!(food(&w.g), (bright - 1).max(0));
    assert_eq!(w.g.unit_innate_spell(priest), Some(w.spell("SPELL_FLARE")));
    assert_eq!(w.g.city_production_modifier_unit(cap, ty), prod - 25);
    w.g.player_acquire_city(np, captured, false, true, true);
    assert!(w.g.second_sun(np));
    assert!(!w.g.doom_night_strikes(Some(np)));
    assert_eq!(food(&w.g), bright);
    assert_eq!(w.g.unit_innate_spell(priest), Some(w.spell("SPELL_SUNBURST")));
    assert_eq!(w.g.city_guard_muster_change(home), muster);
    let (x, y) = w.g.map.xy(w.g.city_plot(cap));
    let soldier = w.g.player_init_unit(np, ty, x, y, None, None);
    let speed = w.g.unit_engage_speed(soldier);
    w.g.city_add_production_experience(cap, soldier, false);
    assert_eq!(w.g.unit_engage_speed(soldier), speed + 1);
    let king = w.hero(np, "UNIT_SLITHERKING");
    w.g.unit_set_damage(king, 100, None);
    if w.g.units.contains(king) {
        assert!(w.g.units[king].death_delay);
        w.g.unit_kill(king, false, None);
    }
    assert!(w.has_class(cap, "BUILDINGCLASS_TOMB_LIVING_KING"));
    let mummy = d.t::<UnitType>("UNIT_ROYAL_MUMMY");
    assert_eq!(w.g.city_guard_type(cap), mummy);
    let guards = w.g.city_guard_units(cap);
    assert!(!guards.is_empty());
    assert!(guards.iter().all(|&u| w.g.units[u].unit_type == mummy && w.has(u, "PROMOTION_UNDEAD")));
    assert!(w.g.unit_get_damage_type_resist(guards[0], DamageType::DAMAGE_FIRE) < 0);
}

#[test]
fn the_republic_levies_a_kept_city_once_using_its_religions_before_the_purge() {
    let mut w = world();
    let d = w.g.d;
    let home = w.city(w.p0, &[]);
    let city = w.city(w.p0, &[w.g.city_plot(home)]);
    let q = w.g.city_plot(city);
    w.g.city_set_population(city, 8);
    let order = d.t("RELIGION_THE_ORDER");
    let leaves = d.t("RELIGION_FELLOWSHIP_OF_LEAVES");
    w.g.set_holy_city(order, Some(city), false);
    w.g.city_set_has_religion(city, leaves, true, false, false);
    let host = w.scorched();
    let start = w.g.players[host].units.clone();
    w.g.player_acquire_city(host, city, true, false, true);
    let kept = w.g.map.plots[q].plot_city.unwrap();
    assert_eq!(w.g.cities[kept].owner, host);
    assert!(!w.g.cities[kept].has_religion[order] && !w.g.cities[kept].has_religion[leaves]);
    let n = (w.g.cities[kept].population as usize + 1) / 2;
    for (name, count) in [("UNIT_NATIONAL_GUARD", n), ("UNIT_VOLTIGEUR", 2), ("UNIT_PEOPLES_CANNON", 1)] {
        let recruits: Vec<_> = w.units_of(host, name).into_iter().filter(|u| !start.contains(u)).collect();
        assert_eq!(recruits.len(), count, "{name}");
        assert!(recruits.iter().all(|&u| w.g.unit_plot(u) == q && w.g.unit_moves_left(u) == 0));
    }
    let guard = "UNIT_NATIONAL_GUARD";
    let after = w.units_of(host, guard).len();
    w.g.player_acquire_city(w.p0, kept, false, true, true);
    let back = w.g.map.plots[q].plot_city.unwrap();
    w.g.player_acquire_city(host, back, true, false, true);
    assert_eq!(w.units_of(host, guard).len(), after, "no repeat levy on recapture");
}

#[test]
fn volunteers_use_formation_places_but_no_upkeep_or_free_soldier_slots() {
    let mut w = world();
    let p = w.scorched();
    let c = w.g.player_get_capital_city(p).unwrap();
    let (x, y) = w.g.map.xy(w.g.city_plot(c));
    let cost = w.g.player_calculate_unit_cost(p);
    let paid = w.g.player_soldier_tally(p).soldiers;
    for _ in 0..40 {
        let u = w.g.player_init_unit(p, w.g.d.t("UNIT_NATIONAL_GUARD"), x, y, None, None);
        assert!(w.g.unit_is_army_unit(u));
        assert!(w.g.unit_squad_place_cost(u) > 0);
    }
    assert_eq!(w.g.player_calculate_unit_cost(p), cost);
    assert_eq!(w.g.player_soldier_tally(p).soldiers, paid);
}
