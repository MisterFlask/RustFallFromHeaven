//! Technology is in no deal (the owner's decision of 2026-11-28; docs/PORTING.md "Changes from
//! FFH2"): not offered, asked for, given or put in a peace treaty, between two civilizations that
//! can otherwise trade. On a situation built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::structs::TradeData;
use ffh_data::*;

fn item(item_type: TradeableItem, data: i32) -> TradeData {
    TradeData { item_type, data, offering: false, hidden: false }
}

/// Two civilizations that have met, can trade gold, and research: player 0 knows a technology
/// player 1 can research. Returns the game, the two players and that technology.
fn two_civs() -> (Game, PlayerId, PlayerId, TechType) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_meet(t0, t1, false);
    for (p, t) in [(p0, t0), (p1, t1)] {
        g.players[p].founded_first_city = true;
        g.players[p].gold = 500;
        g.teams[t].gold_trading_count += 1;
    }
    let tech = d.techs.keys().find(|&x| !g.team_is_has_tech(t0, Some(x)) && !g.team_is_has_tech(t1, Some(x)) && g.player_can_research(p1, x)).expect("a technology player 1 can research");
    g.team_set_has_tech(t0, tech, true, Some(p0), false, false);
    (g, p0, p1, tech)
}

#[test]
fn a_technology_is_in_no_deal() {
    let (mut g, p0, p1, tech) = two_civs();
    let t1 = g.players[p1].team;
    let tech_item = item(TradeableItem::TRADE_TECHNOLOGIES, tech.i());
    let gold = item(TradeableItem::TRADE_GOLD, 50);
    // The two can trade: gold goes both ways, and player 1 could research the technology.
    assert!(g.player_can_trade_item(p0, p1, &gold, false) && g.player_can_trade_item(p1, p0, &gold, false));
    assert!(g.player_can_research(p1, tech) && !g.team_is_has_tech(t1, Some(tech)));
    // The technology is never a trade item, asked or offered, denial tested or not.
    for test_denial in [false, true] {
        assert!(!g.player_can_trade_item(p0, p1, &tech_item, test_denial));
    }

    // A deal: the technology for gold. Not made, forced or not; the gold stays too.
    let gold1 = g.players[p1].gold;
    for force in [false, true] {
        g.implement_deal(p0, p1, &[tech_item.clone()], &[gold.clone()], force);
        assert!(!g.team_is_has_tech(t1, Some(tech)), "force {force}");
        assert_eq!(g.players[p1].gold, gold1);
    }
    // A gift (nothing asked in return), forced or not.
    for force in [false, true] {
        g.implement_deal(p0, p1, &[tech_item.clone()], &[], force);
        assert!(!g.team_is_has_tech(t1, Some(tech)), "force {force}");
    }
    // A gift of gold still goes through.
    g.implement_deal(p1, p0, &[gold.clone()], &[], false);
    assert_eq!(g.players[p1].gold, gold1 - 50);
}

#[test]
fn a_peace_treaty_holds_no_technology() {
    let (mut g, p0, p1, tech) = two_civs();
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_declare_war(t0, t1, false, None);
    assert!(g.at_war(t0, t1));
    let peace = item(TradeableItem::TRADE_PEACE_TREATY, 0);
    let tech_item = item(TradeableItem::TRADE_TECHNOLOGIES, tech.i());
    assert!(!g.player_can_trade_item(p0, p1, &tech_item, false));
    // Peace with a technology as reparations: no deal, no technology, the war goes on.
    for force in [false, true] {
        g.implement_deal(p0, p1, &[peace.clone(), tech_item.clone()], &[peace.clone()], force);
        assert!(!g.team_is_has_tech(t1, Some(tech)), "force {force}");
        assert!(g.at_war(t0, t1), "force {force}");
    }
    // The treaty alone is signed.
    g.implement_deal(p0, p1, &[peace.clone()], &[peace], false);
    assert!(!g.at_war(t0, t1));
    assert!(!g.team_is_has_tech(t1, Some(tech)));
}
