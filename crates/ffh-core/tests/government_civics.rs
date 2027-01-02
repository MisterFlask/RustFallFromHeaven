//! Theocracy, Magocracy and Republic (docs/PORTING.md, "Three governments worth their technologies").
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

/// Two players, a city each.
fn cities() -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.players[0].civ = Some(d.t("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t("LEADER_SABATHIEL"));
    let mut g = Game::new(d, setup);
    g.game_init();
    let found = |g: &mut Game, p: PlayerId| {
        let u = g.players[p].units[0];
        let (x, y) = (g.units[u].x, g.units[u].y);
        g.player_init_city(p, x, y, true, true)
    };
    let c = found(&mut g, P);
    found(&mut g, O);
    (g, c)
}

/// The modifiers of [production, commerce, food] in city `c`.
fn modifiers(g: &Game, c: CityId) -> [i32; 3] {
    [YieldType::YIELD_PRODUCTION, YieldType::YIELD_COMMERCE, YieldType::YIELD_FOOD].map(|y| g.city_base_yield_rate_modifier(c, y, 0))
}

/// The commerce a city holds is what the rules work out now.
fn assert_fresh(g: &mut Game, c: CityId) {
    let held = g.cities[c].commerce_rate;
    g.city_update_commerces(c);
    assert_eq!(held, g.cities[c].commerce_rate);
}

fn follow(g: &mut Game, p: PlayerId, r: ReligionType) {
    adopt(g, p, "CIVIC_RELIGION");
    g.player_set_last_state_religion(p, Some(r));
    assert_eq!(g.player_get_state_religion(p), Some(r));
}

#[test]
fn theocracy_pays_where_one_faith_is_followed() {
    let (mut g, c) = cities();
    let (order, veil) = (g.d.t::<ReligionType>("RELIGION_THE_ORDER"), g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
    follow(&mut g, P, order);
    let was = modifiers(&g, c);
    let more = |g: &Game| {
        let now = modifiers(g, c);
        [0, 1, 2].map(|i| now[i] - was[i])
    };
    adopt(&mut g, P, "CIVIC_THEOCRACY");
    assert_eq!(more(&g), [0; 3], "the state religion is not there");
    g.city_set_has_religion(c, order, true, false, false);
    assert_eq!(more(&g), [20, 20, 0]);
    assert_fresh(&mut g, c);
    g.city_set_has_religion(c, veil, true, false, false);
    assert_eq!(more(&g), [0; 3], "a second religion");
    assert_fresh(&mut g, c);
    g.city_set_has_religion(c, veil, false, false, false);
    assert_eq!(more(&g), [20, 20, 0]);
    g.player_set_last_state_religion(P, Some(veil));
    assert_eq!(more(&g), [0; 3], "another state religion");
    assert_fresh(&mut g, c);
    g.player_set_last_state_religion(P, Some(order));
    adopt(&mut g, P, "CIVIC_DESPOTISM");
    assert_eq!(more(&g), [0; 3]);
    assert_fresh(&mut g, c);
}

#[test]
fn theocracy_trains_disciples() {
    let (mut g, c) = cities();
    let xp = |g: &Game| ["UNIT_DISCIPLE_THE_ORDER", "UNIT_WARRIOR"].map(|u| g.city_production_experience(c, Some(g.d.t(u))));
    let was = xp(&g);
    adopt(&mut g, P, "CIVIC_THEOCRACY");
    assert_eq!(xp(&g), [was[0] + 4, was[1]]);
}

/// The weariness of a war against another faith makes no one unhappy; that of a war against the same
/// faith, or against an empire without one, does.
#[test]
fn theocracy_is_content_in_a_holy_war() {
    let (mut g, _) = cities();
    let (order, veil) = (g.d.t::<ReligionType>("RELIGION_THE_ORDER"), g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
    let (t, o) = (g.players[P].team, g.players[O].team);
    follow(&mut g, P, order);
    adopt(&mut g, P, "CIVIC_THEOCRACY");
    g.team_meet(t, o, false);
    g.team_declare_war(t, o, false, None);
    g.team_set_war_weariness(t, o, 1_000_000);
    let anger = |g: &mut Game| {
        g.player_update_war_weariness_percent_anger(P);
        g.player_get_war_weariness_percent_anger(P)
    };
    assert!(anger(&mut g) > 0, "they have no religion");
    follow(&mut g, O, order);
    assert!(anger(&mut g) > 0, "they have ours");
    follow(&mut g, O, veil);
    assert_eq!(anger(&mut g), 0);
    adopt(&mut g, P, "CIVIC_DESPOTISM");
    assert!(g.player_get_war_weariness_percent_anger(P) > 0, "without a new turn");
}

#[test]
fn republic_trades_in_peace() {
    let (mut g, c) = cities();
    let (t, o) = (g.players[P].team, g.players[O].team);
    g.team_meet(t, o, false);
    let was = modifiers(&g, c);
    adopt(&mut g, P, "CIVIC_REPUBLIC");
    let peace = [was[0], was[1] + 10, was[2]];
    assert_eq!(modifiers(&g, c), peace);
    assert_fresh(&mut g, c);
    g.team_declare_raid(o, t, false);
    assert!(g.team_in_raid_war(t, o));
    assert_eq!(modifiers(&g, c), peace, "a raid war");
    g.team_make_peace(t, o, false);
    g.team_declare_war(o, t, false, None);
    assert_eq!(modifiers(&g, c), was);
    assert_fresh(&mut g, c);
    g.team_make_peace(t, o, false);
    assert_eq!(modifiers(&g, c), peace);
    assert_fresh(&mut g, c);
}

#[test]
fn magocracy_studies_in_mage_guilds_and_on_mana() {
    let (mut g, c) = cities();
    let d = g.d;
    let research = CommerceType::COMMERCE_RESEARCH;
    let base = |g: &Game| g.city_base_commerce_rate_times100(c, research);
    let plot = (1..g.cities[c].working_plot.len()).find(|&i| g.city_index_plot(c, i).is_some_and(|q| g.city_can_work(c, q) && g.map.plots[q].bonus_type.is_none())).unwrap();
    let q = g.city_index_plot(c, plot).unwrap();
    g.plot_set_bonus_type(q, Some(d.t("BONUS_MANA_FIRE")));
    g.city_set_working_plot(c, plot, false);
    g.city_set_num_real_building(c, d.t("BUILDING_MAGE_GUILD"), 1);
    let idle = base(&g);
    g.city_set_working_plot(c, plot, true);
    let worked = base(&g);
    let modifier = g.city_total_commerce_rate_modifier(c, research);
    adopt(&mut g, P, "CIVIC_MAGOCRACY");
    assert_eq!((g.city_mana_research(c), base(&g) - worked), (5, 1000), "the guild and the tile");
    assert_eq!(g.city_total_commerce_rate_modifier(c, research), modifier, "no percentage");
    assert_fresh(&mut g, c);
    g.city_set_working_plot(c, plot, false);
    assert_eq!((g.city_mana_research(c), base(&g) - idle), (0, 500));
    assert_fresh(&mut g, c);
    adopt(&mut g, P, "CIVIC_DESPOTISM");
    assert_eq!(base(&g), idle);
    assert_fresh(&mut g, c);
}

/// Under Theocracy a priest purges a city without the Inquisitor promotion; a disciple does not, and no
/// priest does under another government.
#[test]
fn theocracy_lets_priests_hold_inquisitions() {
    let (mut g, c) = cities();
    let d = g.d;
    let (order, veil) = (d.t::<ReligionType>("RELIGION_THE_ORDER"), d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
    let spell = d.t::<SpellType>("SPELL_INQUISITION");
    g.set_holy_city(veil, None, false);
    for r in [order, veil] {
        g.city_set_has_religion(c, r, true, false, false);
    }
    g.set_holy_city(veil, None, false);
    follow(&mut g, P, order);
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let [priest, disciple] = ["UNIT_PRIEST_OF_THE_ORDER", "UNIT_DISCIPLE_THE_ORDER"].map(|u| g.player_init_unit(P, d.t(u), x, y, None, None));
    assert!(!g.unit_can_cast(priest, spell, false));
    adopt(&mut g, P, "CIVIC_THEOCRACY");
    assert!(g.unit_can_cast(priest, spell, false) && !g.unit_can_cast(disciple, spell, false));
    g.unit_cast(priest, spell);
    for _ in 0..3 {
        g.unit_do_turn(priest);
    }
    assert!(g.cities[c].has_religion[order] && g.city_has_one_faith(c));
}
