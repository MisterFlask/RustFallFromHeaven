//! Liberty, Scholarship, Social Order, Pacifism and Consumption (docs/PORTING.md, "Five Cultural
//! Values with a use each").
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P: PlayerId = PlayerId(0);
const O: PlayerId = PlayerId(1);

fn adopt(g: &mut Game, p: PlayerId, name: &str) {
    let civic = g.d.t::<CivicType>(name);
    g.player_set_civics(p, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
}

/// Two players, a city each, both under Nationhood.
fn cities() -> (Game, CityId, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.players[0].civ = Some(d.t("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t("LEADER_SABATHIEL"));
    let mut g = Game::new(d, setup);
    g.game_init();
    let found = |g: &mut Game, p: PlayerId| {
        let u = g.players[p].units[0];
        let (x, y) = (g.units[u].x, g.units[u].y);
        adopt(g, p, "CIVIC_NATIONHOOD");
        g.player_init_city(p, x, y, true, true)
    };
    let (c, o) = (found(&mut g, P), found(&mut g, O));
    (g, c, o)
}

/// A land tile without a city far enough from every city.
fn site(g: &Game) -> (i32, i32) {
    let free = |q: &PlotIdx| {
        let (x, y) = g.map.xy(*q);
        !g.plot_is_water(*q) && g.cities.iter().all(|(_, c)| (c.x - x).abs().max((c.y - y).abs()) > 3)
    };
    g.map.xy((0..g.map.num_plots()).map(|i| PlotIdx(i as u32)).find(free).expect("a site"))
}

/// The free Bards, Great People points and points toward a Great Prophet of city `c`.
fn given(g: &Game, c: CityId) -> [i32; 3] {
    let prophet = g.d.t::<UnitType>("UNIT_PROPHET");
    [g.cities[c].free_specialist_count[g.d.t::<SpecialistType>("SPECIALIST_ARTIST")], g.cities[c].base_great_people_rate, g.cities[c].great_people_unit_rate[prophet]]
}

/// Liberty's Bard and Pacifism's points come with the civic and go with it, in every city: one
/// founded under the civic, one that changes hands.
#[test]
fn every_city_has_what_its_owners_civic_gives() {
    let bard = ffh_data::global().specialists[ffh_data::global().t::<SpecialistType>("SPECIALIST_ARTIST")].great_people_rate_change;
    for (name, gift) in [("CIVIC_LIBERTY", [1, bard, 0]), ("CIVIC_PACIFISM", [0, 2, 2])] {
        let (mut g, c, o) = cities();
        let was = given(&g, c);
        let plus = |a: [i32; 3]| [0, 1, 2].map(|i| a[i] + gift[i]);
        adopt(&mut g, P, name);
        assert_eq!(given(&g, c), plus(was), "{name}");
        assert_eq!(g.city_total_free_specialists(c), 0, "{name}: no specialist to choose");
        let (x, y) = site(&g);
        let new = g.player_init_city(P, x, y, true, true);
        assert_eq!(given(&g, new), plus([0; 3]), "{name}: a city founded");
        // Taken from us it loses ours; taken by us it gets one, not two.
        let theirs = given(&g, o);
        let (tx, ty) = (g.cities[new].x, g.cities[new].y);
        g.player_acquire_city(O, new, false, false, true);
        let lost = g.map.plots[g.map.plot_xy(tx, ty).unwrap()].plot_city.unwrap();
        assert_eq!(given(&g, lost), [0; 3], "{name}: a city lost");
        adopt(&mut g, O, name);
        assert_eq!(given(&g, o), plus(theirs), "{name}");
        g.player_acquire_city(P, lost, false, false, true);
        let back = g.map.plots[g.map.plot_xy(tx, ty).unwrap()].plot_city.unwrap();
        assert_eq!(given(&g, back), plus([0; 3]), "{name}: a city passed between two that run it");
        adopt(&mut g, P, "CIVIC_NATIONHOOD");
        assert_eq!((given(&g, c), given(&g, back)), (was, [0; 3]), "{name}: dropped");
    }
}

/// Pacifism's points bring a Great Prophet in a city without specialists.
#[test]
fn pacifism_earns_great_prophet_points() {
    let (mut g, c, _) = cities();
    assert_eq!(g.city_great_people_rate(c), 0);
    adopt(&mut g, P, "CIVIC_PACIFISM");
    assert_eq!(g.city_great_people_rate(c), 3, "2, and half as many again");
}

/// Consumption: a gold in the city for each luxury it has, at once as it comes and goes; not for
/// food, mana or a second copy.
#[test]
fn consumption_pays_for_luxuries() {
    let (mut g, c, _) = cities();
    let d = g.d;
    let gold = CommerceType::COMMERCE_GOLD;
    let bare = g.city_num_luxuries(c);
    let plain = g.city_base_commerce_rate_times100(c, gold);
    adopt(&mut g, P, "CIVIC_CONSUMPTION");
    let held = |g: &Game| g.city_base_commerce_rate_times100(c, gold) - plain;
    assert_eq!(held(&g), 100 * bare);
    let fresh = |g: &mut Game| {
        let rate = g.cities[c].commerce_rate;
        g.city_update_commerces(c);
        assert_eq!(rate, g.cities[c].commerce_rate, "the commerce a city holds is what the rules work out now");
    };
    let mut want = bare;
    for (name, more) in [("BONUS_SILK", 1), ("BONUS_SILK", 0), ("BONUS_WINE", 1), ("BONUS_WHEAT", 0), ("BONUS_MANA_ENCHANTMENT", 0)] {
        let b = d.t::<BonusType>(name);
        let more = if g.city_has_bonus(c, b) { 0 } else { more };
        g.city_change_num_bonuses(c, b, 1);
        want += more;
        assert_eq!(held(&g), 100 * want, "{name}");
        fresh(&mut g);
    }
    g.city_change_num_bonuses(c, d.t("BONUS_SILK"), -2);
    assert_eq!(held(&g), 100 * (want - i32::from(!g.city_has_bonus(c, d.t("BONUS_SILK")))));
    fresh(&mut g);
    adopt(&mut g, P, "CIVIC_NATIONHOOD");
    assert_eq!(held(&g), 0);
    fresh(&mut g);
}

/// Social Order: 3 production and 3 gold from each Courthouse and Basilica, whether it stood before
/// the civic or comes under it, and 50 points of defence in each city, which its guards' HP follow.
#[test]
fn social_order_pays_for_courts_and_defends_cities() {
    let (mut g, c, o) = cities();
    let d = g.d;
    let gold = CommerceType::COMMERCE_GOLD;
    let guard = g.city_guard_units(c)[0];
    // [production, gold, defence, a guard's HP, the other player's defence]
    let has = |g: &Game| [g.cities[c].base_yield_rate[YieldType::YIELD_PRODUCTION.idx()], g.city_base_commerce_rate_times100(c, gold) / 100, g.city_guard_defense(c), g.unit_engage_max_hp(guard), g.city_guard_defense(o)];
    g.city_set_num_real_building(c, d.t("BUILDING_COURTHOUSE"), 1);
    let was = has(&g);
    let hp = was[3] * 100 / (100 + was[2]);
    adopt(&mut g, P, "CIVIC_SOCIAL_ORDER");
    let now = has(&g);
    assert_eq!([now[0], now[1], now[2], now[4]], [was[0] + 3, was[1] + 3, was[2] + 50, was[4]]);
    assert!((now[3] - was[3] - hp / 2).abs() <= 1, "{} HP, {} under the civic", was[3], now[3]);
    // (The Basilica needs the Order in the city and as the state religion.)
    let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
    g.city_set_has_religion(c, order, true, false, false);
    g.player_set_last_state_religion(P, Some(order));
    let before = has(&g);
    g.city_set_num_real_building(c, d.t("BUILDING_BASILICA"), 1);
    let after = has(&g);
    assert_eq!([after[0] - before[0], after[1] - before[1]], [3, 3]);
    adopt(&mut g, P, "CIVIC_NATIONHOOD");
    let dropped = has(&g);
    assert_eq!([after[0] - dropped[0], after[1] - dropped[1], after[2] - dropped[2]], [6, 6, 50]);
}

/// Scholarship: 2 research a specialist.
#[test]
fn scholarship_pays_for_specialists() {
    let (mut g, c, _) = cities();
    adopt(&mut g, P, "CIVIC_SCHOLARSHIP");
    let sage = g.d.t::<SpecialistType>("SPECIALIST_SCIENTIST");
    let base = |g: &Game| g.city_base_commerce_rate_times100(c, CommerceType::COMMERCE_RESEARCH);
    let before = base(&g);
    g.city_change_free_specialist_count(c, sage, 1);
    assert_eq!(base(&g) - before, 100 * (g.d.specialists[sage].commerce_change[CommerceType::COMMERCE_RESEARCH.idx()] + 2));
}
