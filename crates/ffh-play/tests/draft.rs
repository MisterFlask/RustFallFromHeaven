//! The city query, command validator and the applied draft must all quote the same unit.
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, CmdErr, Command, Ctx, Plan};
use ffh_play::json::Json;
use ffh_play::view::{self, Viewer};

#[test]
fn city_offers_survive_the_command_round_trip_and_stale_orders_are_rejected() {
    let d = ffh_data::global();
    let p = PlayerId(0);
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.players[0].civ = Some(d.t("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t("LEADER_CAPRIA"));
    let mut g = Game::new(d, setup);
    g.game_init();
    let u = &g.units[g.players[p].units[0]];
    let c = g.player_init_city(p, u.x, u.y, true, true);
    g.city_set_population(c, 4);
    g.player_army_sync(p);
    g.player_squad_sync(p);
    for tech in ["TECH_ARCHERY", "TECH_IRON_WORKING"] {
        g.team_set_has_tech(g.players[p].team, d.t(tech), true, Some(p), false, false);
    }
    for building in ["BUILDING_TRAINING_YARD", "BUILDING_ARCHERY_RANGE"] {
        g.city_set_num_real_building(c, d.t(building), 1);
    }
    let city = |g: &Game| view::city::city(&Viewer::new(g, p, false), c).unwrap();
    let before = city(&g);
    assert_eq!(before.get("can_conscript").unwrap().as_bool(), Some(true));
    let draft = before.get("draft").unwrap();
    assert_eq!(draft.get("anger").unwrap().as_i64(), Some(2));
    let choices = draft.get("choices").unwrap().as_arr().unwrap();
    let row = |name: &str| choices.iter().find(|x| x.get("unit").unwrap().as_i64() == Some(d.t::<UnitType>(name).idx() as i64)).unwrap();
    assert_eq!(row("UNIT_CHAMPION").get("enabled").unwrap().as_bool(), Some(false));
    assert_eq!(row("UNIT_ARCHER").get("population").unwrap().as_i64(), Some(1));
    let plan = |g: &Game, args: &str| {
        let j = Json::parse(&format!(r#"{{"c":"do_task","city":{},"task":"TASK_CONSCRIPT"{args}}}"#, c.0)).unwrap();
        let cmd = Command::from_json(d, &j)?;
        command::validate(g, p, &cmd, &Ctx { events: &[] })
    };
    assert!(matches!(plan(&g, ""), Ok(Plan::Apply(_))));
    assert!(matches!(plan(&g, r#","data1":"UNIT_CHAMPION""#), Err(CmdErr::Cannot(x)) if x.contains("population 5")));
    assert!(matches!(plan(&g, r#","data1":"UNIT_WORKER""#), Err(CmdErr::Cannot(_))));
    for n in [-2, 999999] {
        assert!(matches!(plan(&g, &format!(r#","data1":{n}"#)), Err(CmdErr::Invalid(_))));
    }
    g.city_set_population(c, 5);
    let args = format!(r#","data1":{}"#, row("UNIT_ARCHER").get("unit").unwrap());
    let Plan::Apply(action) = plan(&g, &args).unwrap() else { panic!("draft") };
    command::apply(&mut g, p, &action);
    assert_eq!(g.cities[c].population, 4);
    assert_eq!(g.units[*g.players[p].units.last().unwrap()].unit_type, d.t("UNIT_ARCHER"));
    assert!(matches!(plan(&g, &args), Err(CmdErr::Cannot(x)) if x.contains("drafted this turn")));
    assert_eq!(city(&g).get("can_conscript").unwrap().as_bool(), Some(false));
}
