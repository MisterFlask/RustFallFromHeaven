//! The decks in the views and commands (docs/CARDS.md): a great person's card and its Discover
//! action, the card world spells and their targets (`cast_at`), and the Armageddon deck as the
//! human knows it. Each test builds its situation by hand in a game that cannot end
//! (`common::STEADY`), and asserts what the views and commands do with it, never a seed's story.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdErr, CmdOk, Command, Confirm, TargetRef};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::Query;
use ffh_play::{Json, Session, SessionOptions, Stop};

/// A duel at the human's first control point, its capital founded.
fn duel(seed: u32) -> Session {
    let ng = common::steady_duel(seed);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    let r = s.execute(&Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    s
}

/// The human's team learns `tech`.
fn learn(s: &mut Session, tech: &str) {
    let h = s.human;
    let team = s.g.players[h].team;
    let t = s.g.d.t::<TechType>(tech);
    s.g.team_set_has_tech(team, t, true, Some(h), false, false);
}

fn arr<'a>(j: &'a Json, k: &str) -> &'a [Json] {
    j.get(k).and_then(Json::as_arr).unwrap_or(&[])
}

/// The human's world action for `spell`, if listed.
fn world_action(s: &Session, spell: SpellType) -> Option<Json> {
    let view = s.query(&Query::View).unwrap();
    arr(view.get("me").unwrap(), "world_actions").iter().find(|a| a.get("spell").and_then(Json::as_i64) == Some(spell.idx() as i64)).cloned()
}

fn flag(j: &Json, k: &str) -> bool {
    j.get(k).and_then(Json::as_bool).unwrap_or(false)
}

/// A target of an action's `targets` as `cast_at` takes it.
fn target_ref(t: &Json) -> TargetRef {
    let j = ffh_play::jobj! { "target" => t.get("target").unwrap().clone() };
    TargetRef::from_json(&j, "target").unwrap()
}

#[test]
fn a_card_world_spell_is_cast_at_a_choice_target() {
    let mut s = duel(31);
    let d = s.g.d;
    let h = s.human;
    let spell = d.t::<SpellType>("SPELL_LEGACY_OF_KINGS");
    assert!(world_action(&s, spell).is_none(), "not offered before the card is known");
    learn(&mut s, "TECH_CARD_LEGACY_OF_KINGS");
    let a = world_action(&s, spell).expect("the card's world spell is the empire's action");
    assert!(flag(&a, "enabled") && flag(&a, "once") && !flag(&a, "cast"));
    assert_eq!(a.get("target_kind").and_then(Json::as_str), Some("choice"));
    let targets = arr(&a, "targets");
    let lacks: Vec<TraitType> = ffh_core::ffh::cards::deck_ui::legacy_traits(&s.g, h);
    assert_eq!(targets.len(), lacks.len(), "one option per trait the leader lacks");
    for (t, &tr) in targets.iter().zip(&lacks) {
        assert_eq!(t.get("label").and_then(Json::as_str), Some(d.text.name(&d.traits[tr].base.description)), "a choice is named");
        assert_eq!(t.get("info"), Some(&ffh_play::jarr!["TraitType", tr.idx() as i64]), "and points at its trait's help");
        assert_eq!(t.get("at"), Some(&Json::Null));
    }
    let caster = UnitId(a.get("caster").and_then(Json::as_i64).unwrap() as u32);
    let before = s.g.save();

    // Refused: a trait the leader has, a target of the wrong kind, another's unit, the untargeted
    // command, a spell without a target.
    let has = d.traits.keys().find(|&t| s.g.players[h].traits[t]).expect("the leader has a trait");
    let cast = |target: TargetRef, confirmed: bool| Command::CastAt { unit: caster, spell, target, confirmed };
    assert!(matches!(s.execute(&cast(TargetRef::Choice(has.idx() as i32), true)), Err(CmdErr::Cannot(_))));
    assert!(matches!(s.execute(&cast(TargetRef::Plot(0, 0), true)), Err(CmdErr::Invalid(_))));
    let theirs = s.g.units.iter().find(|(_, u)| u.owner != h).map(|(id, _)| id).unwrap();
    assert!(matches!(s.execute(&Command::CastAt { unit: theirs, spell, target: TargetRef::Choice(0), confirmed: true }), Err(CmdErr::NotOwner)));
    let untargeted = Command::DoCommand { units: vec![caster], command: CommandType::COMMAND_CAST, data1: spell.idx() as i32, data2: -1, alt: false, confirmed: true };
    assert!(matches!(s.execute(&untargeted), Err(CmdErr::Invalid(_))));
    let plain = d.spells.keys().find(|&x| d.spells[x].target.is_none()).unwrap();
    assert!(matches!(s.execute(&Command::CastAt { unit: caster, spell: plain, target: TargetRef::Choice(0), confirmed: true }), Err(CmdErr::Invalid(_))));
    assert!(before == s.g.save(), "refusals change nothing");

    // A valid target: the card spell asks first, then casts.
    let pick = target_ref(&targets[0]);
    match s.execute(&cast(pick, false)) {
        Ok(CmdOk::NeedsConfirm(Confirm::CastGlobal { spell: x })) => assert_eq!(x, spell),
        other => panic!("{other:?}"),
    }
    assert!(before == s.g.save(), "the question changes nothing");
    assert!(matches!(s.execute(&cast(pick, true)), Ok(CmdOk::Applied { .. })));
    assert!(s.g.players[h].traits[lacks[0]] && s.g.players[h].card_traits == vec![lacks[0]]);
    // Spent: still listed, disabled.
    let a = world_action(&s, spell).expect("a spent card spell stays listed");
    assert!(!flag(&a, "enabled") && flag(&a, "cast"));
    assert!(matches!(s.execute(&cast(target_ref(&targets[1]), true)), Err(CmdErr::Cannot(_))), "once a game");
}

#[test]
fn a_plot_target_is_picked_from_the_listed_plots() {
    let mut s = duel(32);
    let d = s.g.d;
    let h = s.human;
    let spell = d.t::<SpellType>("SPELL_STARMETAL_METEOR");
    learn(&mut s, "TECH_CARD_STARMETAL_METEOR");
    let a = world_action(&s, spell).expect("listed");
    assert_eq!(a.get("target_kind").and_then(Json::as_str), Some("plot"));
    assert!(flag(&a, "enabled"), "the capital's land is a target");
    let caster = UnitId(a.get("caster").and_then(Json::as_i64).unwrap() as u32);
    // Each target is picked on the map at its plot.
    let targets = arr(&a, "targets");
    for t in targets {
        let at = t.get("at").and_then(Json::as_arr).unwrap();
        let TargetRef::Plot(x, y) = target_ref(t) else { panic!("a plot target") };
        assert_eq!((at[0].as_i64(), at[1].as_i64()), (Some(x as i64), Some(y as i64)));
    }
    // The capital's plot is not one: refused.
    let c = s.g.players[h].cities[0];
    let (cx, cy) = (s.g.cities[c].x, s.g.cities[c].y);
    let cast = |target: TargetRef| Command::CastAt { unit: caster, spell, target, confirmed: true };
    assert!(matches!(s.execute(&cast(TargetRef::Plot(cx, cy))), Err(CmdErr::Cannot(_))));
    assert!(matches!(s.execute(&cast(TargetRef::Plot(-1, 0))), Err(CmdErr::Invalid(_))), "off the map");
    let TargetRef::Plot(x, y) = target_ref(&targets[0]) else { unreachable!() };
    assert!(matches!(s.execute(&cast(TargetRef::Plot(x, y))), Ok(CmdOk::Applied { .. })));
    let t = s.g.map.plot_xy(x, y).unwrap();
    assert_eq!(s.g.map.plots[t].bonus_type, Some(d.t::<BonusType>("BONUS_MITHRIL")));
    // The message reached the human.
    assert!(s.messages().iter().any(|m| m.text.starts_with("Starmetal Meteor: Mithril at")), "{:?}", s.messages());
}

#[test]
fn a_unit_target_lists_the_human_units_by_plot() {
    let mut s = duel(33);
    let d = s.g.d;
    let h = s.human;
    let spell = d.t::<SpellType>("SPELL_ANOINTED_CHAMPION");
    learn(&mut s, "TECH_CARD_ANOINTED_CHAMPION");
    let c = s.g.players[h].cities[0];
    let (cx, cy) = (s.g.cities[c].x, s.g.cities[c].y);
    // Two units on the capital's plot: the plot offers both.
    let a1 = s.g.player_init_unit(h, d.t::<UnitType>("UNIT_WARRIOR"), cx, cy, None, None);
    let a2 = s.g.player_init_unit(h, d.t::<UnitType>("UNIT_WARRIOR"), cx, cy, None, None);
    let a = world_action(&s, spell).expect("listed");
    assert_eq!(a.get("target_kind").and_then(Json::as_str), Some("unit"));
    let here: Vec<&Json> = arr(&a, "targets").iter().filter(|t| t.get("at") == Some(&ffh_play::jarr![cx, cy])).collect();
    for u in [a1, a2] {
        assert!(here.iter().any(|t| target_ref(t) == TargetRef::Unit(u)), "unit {} is a target at its plot", u.0);
    }
    assert!(here.iter().all(|t| t.get("label").and_then(Json::as_str).is_some_and(|l| l.contains("level"))));
    let caster = UnitId(a.get("caster").and_then(Json::as_i64).unwrap() as u32);
    assert!(matches!(s.execute(&Command::CastAt { unit: caster, spell, target: TargetRef::Unit(a2), confirmed: true }), Ok(CmdOk::Applied { .. })));
    assert!(s.g.unit_is_hero(a2) && !s.g.unit_is_hero(a1));
}

#[test]
fn astral_leap_is_cast_from_a_selected_unit_in_a_city() {
    let mut s = duel(35);
    let d = s.g.d;
    let h = s.human;
    let leap = d.t::<SpellType>("SPELL_ASTRAL_LEAP");
    learn(&mut s, "TECH_CARD_ASTRAL_LEAP");
    // Not in the top bar: the unit casting it decides whose units leap (`cast_from_selection`).
    assert!(world_action(&s, leap).is_none());
    let c = s.g.players[h].cities[0];
    let (cx, cy) = (s.g.cities[c].x, s.g.cities[c].y);
    let u = s.g.player_init_unit(h, d.t::<UnitType>("UNIT_WARRIOR"), cx, cy, None, None);
    let gq = s.query(&Query::Group { units: vec![u] }).unwrap();
    let a = arr(&gq, "actions").iter().find(|a| a.get("spell").and_then(Json::as_i64) == Some(leap.idx() as i64)).cloned().expect("offered on a unit in a city");
    assert_eq!(a.get("target_kind").and_then(Json::as_str), Some("plot"));
    assert!(!arr(&a, "targets").is_empty());
}

#[test]
fn magocracy_appears_under_sorcery_and_needs_no_wonder() {
    let mut s = duel(34);
    let d = s.g.d;
    let civic = d.t::<CivicType>("CIVIC_MAGOCRACY");
    let tree = s.query(&Query::Techs).unwrap();
    let sources: Vec<_> = arr(&tree, "techs").iter().filter(|t| {
        t.get("unlocks").and_then(|u| u.get("civics")).and_then(Json::as_arr)
            .is_some_and(|list| list.iter().any(|x| x.as_i64() == Some(civic.idx() as i64)))
    }).collect();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].get("tech").and_then(Json::as_i64), Some(d.t::<TechType>("TECH_SORCERY").idx() as i64));
    assert!(sources[0].get("help").and_then(Json::as_str).unwrap().contains("Magocracy"));
    assert!(!s.g.player_can_do_civics(s.human, Some(civic)));
    learn(&mut s, "TECH_SORCERY");
    assert!(s.g.player_can_do_civics(s.human, Some(civic)));
}

#[test]
fn wonders_have_distinct_names_and_match_their_prebuilt_buildings() {
    let d = ffh_data::global();
    let mut names = std::collections::BTreeSet::new();
    for t in d.techs.keys().filter(|&t| ffh_core::deck::is_true_wonder(d, t)) {
        let name = d.text.name(&d.techs[t].base.description);
        assert!(!name.is_empty() && names.insert(name), "missing or duplicate Wonder name: {name}");
        if let Some(b) = ffh_core::deck::wonder_building(d, t) {
            assert_eq!(name, d.text.name(&d.buildings[b].base.description));
        }
        for u in d.units.iter().filter(|u| u.prereq_and_tech == Some(t)) {
            assert_ne!(name, d.text.name(&u.base.description), "Wonder named after its recruit");
        }
        for p in d.promotions.iter().filter(|p| p.tech_prereq == Some(t)) {
            assert_ne!(name, d.text.name(&p.base.description), "Wonder named after its promotion");
        }
    }
}

#[test]
fn a_true_wonder_shows_on_its_city_and_transfers_on_capture() {
    let mut s = duel(34);
    let d = s.g.d;
    let h = s.human;
    let barbarian = s.g.barbarian_player();
    let wonder = d.t::<TechType>("TECH_CARD_ELEMENTAL_FOUNDRY");
    // Ensure a barbarian stronghold with Elemental Foundry exists and is revealed to the human.
    let plot = s
        .g
        .map
        .plot_ids()
        .find(|&t| !s.g.plot_is_water(t) && !s.g.plot_is_impassable(t) && !s.g.plot_is_city(t, false, None))
        .expect("land");
    let (bx, by) = s.g.map.xy(plot);
    s.g.player_found(barbarian, bx, by);
    let barb_city = s.g.map.plots[plot].plot_city.unwrap();
    s.g.city_set_population(barb_city, 2);
    s.g.cities[barb_city].wonder = Some(wonder);
    let team = s.g.players[h].team;
    s.g.plot_set_revealed(plot, team, true, false, None, false);

    // Map view and plot query expose the True Wonder and its tier.
    let view = s.query(&Query::View).unwrap();
    let city = arr(&view, "cities").iter().find(|x| x.get("id").and_then(Json::as_i64) == Some(barb_city.0 as i64)).unwrap();
    assert_eq!(city.get("wonder").and_then(Json::as_i64), Some(wonder.idx() as i64));
    assert_eq!(city.get("wonder_band").and_then(Json::as_i64), Some(2));
    // A barbarian wonder city is a stronghold (KEYWORD_STRONGHOLD).
    assert_eq!(city.get("stronghold").and_then(Json::as_bool), Some(true));
    let pq = s.query(&Query::Plot { x: bx, y: by, units: Vec::new(), squads: false }).unwrap();
    assert_eq!(pq.get("city").and_then(|c| c.get("wonder")).and_then(Json::as_i64), Some(wonder.idx() as i64));
    assert_eq!(pq.get("city").and_then(|c| c.get("stronghold")).and_then(Json::as_bool), Some(true));

    // Capturing the stronghold grants the True Wonder tech and exposes it on the city screen.
    s.g.player_acquire_city(h, barb_city, true, false, true);
    let cap_city = s.g.map.plots[plot].plot_city.unwrap();
    assert!(s.g.teams[team].has_tech[wonder]);
    let cq = s.query(&Query::City { city: cap_city }).unwrap();
    assert_eq!(cq.get("wonder").and_then(Json::as_i64), Some(wonder.idx() as i64));
    assert_eq!(cq.get("wonder_band").and_then(Json::as_i64), Some(2));
    // Held by a civilization, it is no longer a stronghold.
    assert_eq!(cq.get("stronghold").and_then(Json::as_bool), Some(false));
    let view = s.query(&Query::View).unwrap();
    let city = arr(&view, "cities").iter().find(|x| x.get("id").and_then(Json::as_i64) == Some(cap_city.0 as i64)).unwrap();
    assert_eq!(city.get("stronghold").and_then(Json::as_bool), Some(false));

    // The tech's effects name it a Wonder (the owner, 2026-12-19: these are Wonders; never the
    // code's "True Wonder") and say where one comes from: a stronghold, the keyword whose
    // reminder holds the stronghold's rules.
    let data = s.query(&Query::Data).unwrap();
    let entry = &arr(data.get("tables").unwrap(), "TechType")[wonder.idx()];
    let effects = entry.get("effects").and_then(Json::as_str).unwrap();
    assert!(effects.contains("Wonder. Starts the game in a [KW=KEYWORD_STRONGHOLD]Stronghold[\\KW]; cannot be built."), "{effects}");
    assert!(!effects.to_lowercase().contains("wonder (tier") && !effects.contains("True Wonder") && !effects.to_lowercase().contains("held with"), "{effects}");
    let keys: Vec<&str> = arr(entry, "reminders").iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_STRONGHOLD"], "{effects}");
    let spell = &arr(data.get("tables").unwrap(), "SpellType")[d.t::<SpellType>("SPELL_CONVERT_CITY_RANTINE").idx()];
    let keys: Vec<&str> = arr(spell, "reminders").iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_STRONGHOLD"]);
}

/// No text the player reads names a "True Wonder": that is the code's and the docs' name for
/// the Wonders the strongholds hold, which the player reads as Wonders (the owner's rule,
/// 2026-12-19: no internal jargon in what the player is shown). Every text of the data and every
/// entry's effects.
#[test]
fn no_text_names_a_true_wonder() {
    let d = ffh_data::global();
    for (key, text) in d.text.entries() {
        assert!(!text.to_lowercase().contains("true wonder"), "{key}: {text}");
    }
    let data = ffh_play::view::data::data(d);
    let tables = data.get("tables").unwrap();
    for kind in ["TechType", "KeywordType", "SpellType", "BuildingType", "UnitType", "CivicType"] {
        for e in arr(tables, kind) {
            for field in ["effects", "help", "reminder", "name"] {
                if let Some(t) = e.get(field).and_then(Json::as_str) {
                    assert!(!t.to_lowercase().contains("true wonder"), "{kind} {field}: {t}");
                }
            }
        }
    }
}

#[test]
fn an_armageddon_event_starts_for_everyone_and_its_unit_orders_cleanse_or_defile_it() {
    let mut s = duel(35);
    if !s.g.doom.dealt {
        s.g.doom_deal();
    }
    // The Volcanic Spring (40) next to the capital, the events before it over: it starts at the turn's end.
    let h = s.human;
    let site = {
        let g = &s.g;
        let capital = g.city_plot(g.players[h].capital_city.unwrap());
        let (cx, cy) = g.map.xy(capital);
        g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none() && g.map.plots[q].units.is_empty()).min_by_key(|&q| (g.plot_distance(cx, cy, g.map.xy(q).0, g.map.xy(q).1), q)).unwrap()
    };
    let i = s.g.doom_put("DOOM_VOLCANIC_SPRING", 0, site);
    for slot in s.g.doom.slots.iter_mut().filter(|x| x.threshold < 40 && x.card.is_some()) {
        slot.state = ffh_core::deck::doom::DoomState::Cleansed;
    }
    s.g.global_counter = s.g.global_counter_limit * 41 / 100;
    let slot = |s: &Session, t: i64| {
        let view = s.query(&Query::View).unwrap();
        let doom = view.get("me").and_then(|m| m.get("doom")).cloned().unwrap();
        arr(&doom, "slots").iter().find(|x| x.get("threshold").and_then(Json::as_i64) == Some(t)).cloned().unwrap()
    };
    let text = |j: &Json, k: &str| j.get(k).and_then(Json::as_str).unwrap_or_default().to_string();
    let r = s.execute(&Command::EndTurn { force: true, declare_war: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let event = slot(&s, 40);
    assert_eq!((text(&event, "state"), text(&event, "name")), ("running".to_string(), "Volcanic Spring".to_string()));
    assert!(text(&event, "risk").ends_with('.'), "whose cities it would strike: {event}");
    let news = s.messages().iter().find(|m| m.tag == ffh_core::log::LogTag::Doom(ffh_core::log::DoomNews::Started)).expect("the human is told");
    assert!(news.text.starts_with("Armageddon 40: the seal at the "), "{}", news.text);

    // A Champion on the site, its guards gone: both orders, each with what it does and its keyword.
    for u in s.g.doom.slots[i].guards.clone() {
        s.g.unit_kill(u, false, None);
    }
    let (x, y) = s.g.map.xy(site);
    let u = s.g.player_init_unit(h, s.g.d.t::<UnitType>("UNIT_CHAMPION"), x, y, None, None);
    let orders = |s: &Session| -> Vec<Json> {
        let r = s.query(&Query::Group { units: vec![u] }).unwrap();
        arr(&r, "actions").iter().filter(|a| a.get("kind").and_then(Json::as_str) == Some("doom")).cloned().collect()
    };
    let list = orders(&s);
    assert_eq!(list.iter().map(|a| text(a, "label")).collect::<Vec<_>>(), ["Restore seal (3 turns)", "Break seal (3 turns)"]);
    assert!(list.iter().all(|a| flag(a, "enabled") && !text(a, "help").is_empty() && arr(a, "reminders").len() == 1));
    // What a broken seal adds to Planar Gates is told to whoever has one, at that order alone.
    let gates = "Your Planar Gates: +5 charge per turn and +1 creature each.";
    assert!(list.iter().all(|a| !text(a, "help").contains(gates)));
    let (capital, gate) = (s.g.players[h].capital_city.unwrap(), s.g.d.t::<BuildingType>("BUILDING_PLANAR_GATE"));
    s.g.city_set_num_real_building(capital, gate, 1);
    assert_eq!(orders(&s).iter().map(|a| text(a, "help").contains(gates)).collect::<Vec<_>>(), [false, true]);
    s.g.city_set_num_real_building(capital, gate, 0);
    let r = s.execute(&Command::DoomAct { unit: u, defile: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    assert_eq!(s.g.unit_doom_acting(u).map(|(j, a)| (j, a.defile, a.left)), Some((i, false, 3)));
    assert_eq!(arr(&slot(&s, 40), "acts").len(), 1);
    assert!(s.execute(&Command::DoomAct { unit: UnitId(u32::MAX), defile: true }).is_err(), "no such unit");
}

/// The Armageddon screen's lifeboat progress (`me.doom.ending.races`, docs/ARMAGEDDON_ENDING.md):
/// the most cultured city, the Tower of Mastery and the Altar of the Luonnotar, each with the
/// civilizations in the race, a civilization the human has not met unnamed.
#[test]
fn the_ending_lists_the_progress_toward_each_lifeboat() {
    let mut s = duel(35);
    let d = s.g.d;
    let h = s.human;
    let ht = s.g.players[h].team;
    let rival = s.g.civ_player_ids().find(|&p| p != h && s.g.players[p].alive).unwrap();
    let rt = s.g.players[rival].team;
    let mine = s.g.players[h].capital_city.unwrap();
    // The rival's city: founded here where its settler stands, and not on the human's map.
    let settler = s.g.players[rival].units.iter().copied().find(|&u| d.units[s.g.units[u].unit_type].found).unwrap();
    let (x, y) = (s.g.units[settler].x, s.g.units[settler].y);
    let theirs = s.g.player_init_city(rival, x, y, true, true);
    s.g.cities[theirs].revealed[ht] = false;
    s.g.teams[ht].has_met[rt] = false;
    if !s.g.doom.dealt {
        s.g.doom_deal();
    }
    let races = |s: &Session| -> Vec<Json> {
        let view = s.query(&Query::View).unwrap();
        arr(view.get("me").unwrap().get("doom").unwrap().get("ending").unwrap(), "races").to_vec()
    };
    let text = |j: &Json, k: &str| j.get(k).and_then(Json::as_str).unwrap_or_default().to_string();
    let rows = |r: &Json| -> Vec<(String, String, bool, bool)> { arr(r, "rows").iter().map(|x| (text(x, "who"), text(x, "text"), flag(x, "mine"), x.get("x").and_then(Json::as_i64).is_some())).collect() };
    let name = |s: &Session, p: PlayerId| ffh_play::view::player_name(&s.g, p);
    let city = |s: &Session, c: CityId| ffh_play::view::city_name(&s.g, c);
    let build = |s: &mut Session, c: CityId, b: &str, n: i32| s.g.city_set_num_real_building(c, d.t::<BuildingType>(b), n);

    // Nobody in any race.
    let r = races(&s);
    assert_eq!(r.iter().map(|x| text(x, "key")).collect::<Vec<_>>(), ["culture", "tower", "altar"]);
    assert_eq!(r.iter().map(|x| text(x, "label")).collect::<Vec<_>>(), ["Most cultured city", "Tower of Mastery", "Altar of the Luonnotar"]);
    assert!(r.iter().all(|x| rows(x).is_empty()));
    let floor = d.t::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    let need = s.g.culture_threshold(floor);
    assert_eq!(r.iter().map(|x| text(x, "none")).collect::<Vec<_>>(), [format!("No eligible city is Influential. A city is Influential at {need} culture."), "No eligible civilization has a tower.".to_string(), "No eligible civilization has an altar.".to_string()]);

    // The towers: the human's against the two the Tower of Mastery needs; the altar: the rival's
    // stage, unnamed while unmet, ahead of the human's first stage.
    build(&mut s, mine, "BUILDING_TOWER_OF_DIVINATION", 1);
    assert_eq!(rows(&races(&s)[1]), [(name(&s, h), "1 of 2 towers: Divination".to_string(), true, false)]);
    build(&mut s, mine, "BUILDING_TOWER_OF_NECROMANCY", 1);
    build(&mut s, mine, "BUILDING_ALTAR_OF_THE_LUONNOTAR", 1);
    build(&mut s, theirs, "BUILDING_ALTAR_OF_THE_LUONNOTAR_CONSECRATED", 1);
    let r = races(&s);
    assert_eq!(rows(&r[1]), [(name(&s, h), "2 of 2 towers: Divination, Necromancy".to_string(), true, false)]);
    assert_eq!(rows(&r[2]), [("Unknown civilization".to_string(), "Stage 2 of 3 (consecrated)".to_string(), false, false), (name(&s, h), "Stage 1 of 3".to_string(), true, false)]);
    s.g.teams[ht].has_met[rt] = true;
    assert_eq!(rows(&races(&s)[2])[0].0, name(&s, rival));

    // The most cultured city before 100: the human's, named and shown; then the rival's with
    // more culture, its name and place kept back while it is not on the human's map.
    s.g.city_set_culture(mine, h, need, true, true);
    s.g.city_set_culture_level(mine, Some(floor), true);
    let r = races(&s);
    assert_eq!(rows(&r[0]), [(name(&s, h), format!("{} · {need} culture", city(&s, mine)), true, true)]);
    assert_eq!(text(&r[0], "note"), "Shown to everyone from 75. Locks when Armageddon begins.");
    s.g.city_set_culture(theirs, rival, need + 500, true, true);
    s.g.city_set_culture_level(theirs, Some(floor), true);
    s.g.cities[theirs].revealed[ht] = false;
    assert_eq!(rows(&races(&s)[0]), [(name(&s, rival), format!("{} culture", need + 500), false, false)]);

    // The Tower of Mastery, completed by the rival: a lifeboat site, its city and holder known
    // to everyone, met or not.
    build(&mut s, theirs, "BUILDING_TOWER_OF_MASTERY", 1);
    s.g.armageddon_building_built(theirs, d.t::<BuildingType>("BUILDING_TOWER_OF_MASTERY"));
    for met in [false, true] {
        s.g.teams[ht].has_met[rt] = met;
        let r = races(&s);
        assert_eq!(rows(&r[1]), [(name(&s, rival), format!("Built · {}", city(&s, theirs)), false, true), (name(&s, h), "2 of 2 towers: Divination, Necromancy".to_string(), true, false)]);
    }

    // At 100 the most cultured city is locked, and named for everyone.
    s.g.global_counter_limit = 100;
    s.g.global_counter = 100;
    s.g.doom_end_quietly(ffh_core::deck::doom::DoomState::Failed);
    s.g.armageddon_do_turn();
    assert!(s.g.armageddon_began());
    let r = races(&s);
    assert_eq!(rows(&r[0]), [(name(&s, rival), format!("{} · locked", city(&s, theirs)), false, true)]);
    assert_eq!(text(&r[0], "note"), "");
}

/// `ffh-play stage cards`: the saved game loads with the two
/// card spells offered in the top bar, the Great Bard holding its card and an Armageddon event under way.
#[test]
fn the_staged_cards_save_has_card_spells_a_held_card_and_an_event_under_way() {
    let dir = common::TempDir::new("stage-cards");
    let st = ffh_play::stage::cards(&dir.0).expect("staged");
    assert_eq!(st.to_json().get("stage").and_then(Json::as_str), Some("cards"));
    let (bytes, sidecar) = ffh_play::save::read_bundle(&st.save).unwrap();
    let opts = SessionOptions { journal: false, ..SessionOptions::default() };
    let s = Session::load(&bytes, sidecar.as_ref(), Arc::new(AdvisorAnswerer), opts).unwrap();
    for spell in [st.meteor, st.legacy] {
        let a = world_action(&s, spell).expect("a card spell in the top bar");
        assert!(flag(&a, "enabled"), "{}", s.g.d.spells[spell].base.type_);
    }
    let capital = s.g.players[s.human].capital_city.unwrap();
    assert_eq!(s.g.cities[capital].wonder, Some(s.g.d.t::<TechType>("TECH_CARD_ELEMENTAL_FOUNDRY")));
    let event = s.g.doom.slots.iter().position(|x| x.running()).expect("an event under way");
    assert_eq!(s.g.doom_site_name(event), "Standing Stones");
    assert_eq!(s.g.unit_doom_act_refusal(st.champion, false), None, "the Champion can cleanse it");
}

/// The civilization's world spell (docs/CARDS.md, "World rituals"): listed only while its cast is
/// pending.
#[test]
fn the_world_spell_is_listed_while_its_cast_is_pending() {
    let d = ffh_data::global();
    let mut ng = common::steady_duel(33);
    ng.civ = Some(d.t::<CivilizationType>("CIVILIZATION_HIPPUS"));
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    let r = s.execute(&Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    let spell = d.t::<SpellType>("SPELL_WARCRY");
    assert!(world_action(&s, spell).is_none(), "nothing pending: the civilization's world spell is not listed");
    assert!(s.g.player_grant_world_ritual_pending(h).is_some());
    let a = world_action(&s, spell).expect("listed while pending");
    assert!(flag(&a, "pending") && !flag(&a, "enabled"), "untargeted: it takes effect by itself: {a:?}");
    let other = d.t::<SpellType>("SPELL_RALLY");
    assert!(world_action(&s, other).is_none(), "another civilization's is not listed");
}

/// `ffh-play stage stronghold` (docs/CARDS.md, section 1): the human casts Convert City with
/// Rantine in the stronghold through the unit's command. The city and its True Wonder are the
/// human's, Rantine is consumed, and the views answer afterwards.
#[test]
fn the_staged_stronghold_is_converted_by_rantine_who_is_consumed() {
    let dir = common::TempDir::new("stage-stronghold");
    let st = ffh_play::stage::stronghold(&dir.0, "stronghold").expect("staged");
    let int = |k: &str| st.get(k).and_then(Json::as_i64).unwrap_or_else(|| panic!("{k}"));
    let save = std::path::PathBuf::from(st.get("save").and_then(Json::as_str).expect("save"));
    let (bytes, sidecar) = ffh_play::save::read_bundle(&save).unwrap();
    let opts = SessionOptions { journal: false, ..SessionOptions::default() };
    let mut s = Session::load(&bytes, sidecar.as_ref(), Arc::new(AdvisorAnswerer), opts).unwrap();
    let (rantine, spell) = (UnitId(int("rantine") as _), SpellType::from_usize(int("spell") as usize));
    let (x, y) = (int("x") as i32, int("y") as i32);
    let plot = s.g.map.plot_xy(x, y).unwrap();
    let before = s.g.map.plots[plot].plot_city.unwrap();
    assert!(s.g.city_is_stronghold(before), "the staged city is a stronghold");
    let wonder = s.g.cities[before].wonder.unwrap();

    let r = s.execute(&Command::DoCommand { units: vec![rantine], command: CommandType::COMMAND_CAST, data1: spell.idx() as i32, data2: -1, alt: false, confirmed: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");

    let h = s.human;
    let city = s.g.map.plots[plot].plot_city.unwrap();
    assert_eq!(s.g.cities[city].owner, h, "the city is the caster's");
    assert_eq!(s.g.cities[city].wonder, Some(wonder));
    assert!(s.g.teams[s.g.players[h].team].has_tech[wonder], "and its True Wonder with it");
    assert!(!s.g.units.contains(rantine) || s.g.units[rantine].death_delay, "Rantine is consumed");
    let pq = s.query(&Query::Plot { x, y, units: Vec::new(), squads: false }).unwrap();
    assert_eq!(pq.get("city").and_then(|c| c.get("stronghold")).and_then(Json::as_bool), Some(false), "a civilization's wonder city is no stronghold");
    s.query(&Query::View).unwrap();
    // The player's log says what was gained, in the game's words (a Wonder, with its city).
    let told = format!("Wonder gained with {}: {}.", s.g.d.text.name(&s.g.cities[city].name), s.g.d.text.name(&s.g.d.techs[wonder].base.description));
    let log = s.query(&Query::Log { since: 0 }).unwrap();
    let texts: Vec<&str> = arr(&log, "entries").iter().filter_map(|e| e.get("text").and_then(Json::as_str)).collect();
    assert!(texts.contains(&told.as_str()), "{told}: {texts:?}");
    assert!(!texts.iter().any(|t| t.to_lowercase().contains("true wonder")), "{texts:?}");
}

/// Text without its `[...]` marks (icons, colours, line breaks).
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for ch in s.chars() {
        match ch {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

/// A Wonder that is a wonder building (`deck::wonder_building`: the building stands in the
/// Wonder's stronghold and is never built) reads as one thing: the Wonder's effects neither allow
/// nor construct its building, and the building does not name the Wonder as its requirement.
#[test]
fn a_wonder_and_its_building_read_as_one_thing() {
    let d = ffh_data::global();
    let data = ffh_play::view::data::data(d);
    let tables = data.get("tables").unwrap();
    let mut n = 0;
    for t in d.techs.keys().filter(|&t| ffh_core::deck::is_true_wonder(d, t)) {
        let Some(b) = ffh_core::deck::wonder_building(d, t) else { continue };
        n += 1;
        let name = d.text.name(&d.techs[t].base.description);
        let effects = plain(arr(tables, "TechType")[t.idx()].get("effects").and_then(Json::as_str).unwrap());
        assert!(effects.contains("Wonder. Starts the game in a Stronghold; cannot be built."), "{name}: {effects}");
        for no in ["Can Construct", "Allows ", "Can build the", "When built", "it is built"] {
            assert!(!effects.contains(no), "{name} says {no:?}: {effects}");
        }
        let building = plain(arr(tables, "BuildingType")[b.idx()].get("effects").and_then(Json::as_str).unwrap());
        assert!(!building.contains(&format!("Requires {name}")), "{name}'s building: {building}");
    }
    assert!(n > 0, "no Wonder with a wonder building");
}

/// The Endless Winter in the views: the Armageddon screen's part, the city's mark and the city
/// screen's line, for its own civilization and the others, until it is over.
#[test]
fn the_endless_winter_is_shown_to_everyone() {
    let mut s = duel(35);
    let d = s.g.d;
    let h = s.human;
    let rival = s.g.civ_player_ids().find(|&p| p != h && s.g.players[p].alive).unwrap();
    let settler = s.g.players[rival].units.iter().copied().find(|&u| d.units[s.g.units[u].unit_type].found).unwrap();
    let (x, y) = (s.g.units[settler].x, s.g.units[settler].y);
    let throne = s.g.player_init_city(rival, x, y, true, true);
    if !s.g.doom.dealt {
        s.g.doom_deal();
    }
    let ending = |s: &Session| s.query(&Query::View).unwrap().get("me").unwrap().get("doom").unwrap().get("ending").unwrap().clone();
    let text = |j: &Json, k: &str| j.get(k).and_then(Json::as_str).unwrap_or_default().to_string();
    assert!(ending(&s).get("winter").is_none_or(|w| w.is_null()));
    let project = d.t::<ProjectType>("PROJECT_ASCENSION");
    s.g.ev_project_built(throne, project);
    let e = ending(&s);
    let w = e.get("winter").unwrap();
    let who = ffh_play::view::player_name(&s.g, rival);
    let city = ffh_play::view::city_name(&s.g, throne);
    assert_eq!((text(w, "city"), text(w, "owner"), flag(w, "over")), (city.clone(), who.clone(), false));
    assert_eq!(text(w, "text"), format!("{who} wins alone in {} turns if Auric Ascended is alive and {who} holds {city}.", s.g.winter_turns()));
    assert!(arr(&e, "reminders").iter().any(|r| r.to_string().contains("Endless Winter")));
    // The city, unseen by the human until now, is marked on the map.
    let view = s.query(&Query::View).unwrap();
    let c = arr(&view, "cities").iter().find(|c| c.get("x").and_then(Json::as_i64) == Some(x as i64) && c.get("y").and_then(Json::as_i64) == Some(y as i64)).expect("the city is on the map").clone();
    assert_eq!(text(&c, "winter"), text(w, "text"));
    let auric = s.g.winter().unwrap().auric;
    s.g.unit_kill(auric, false, None);
    let e = ending(&s);
    let w = e.get("winter").unwrap();
    assert!(flag(w, "over"));
    assert_eq!(text(w, "text"), "Auric Ascended is dead.");
}

/// A corruptor's order, screen and ritual (`ffh-play stage corruption`): Corrupt in place of Break with its
/// keyword and Great Bard, the corrupted seals counted, and the Raising of Carcosa refused by the count,
/// then open; raised, the count is gone and the city costs no maintenance.
#[test]
fn a_follower_of_the_overlords_corrupts_seals_and_raises_carcosa() {
    let dir = common::TempDir::new("stage-corruption");
    let text = |j: &Json, k: &str| j.get(k).and_then(Json::as_str).unwrap_or_default().to_string();
    let doom = |s: &Session| s.query(&Query::View).unwrap().get("me").and_then(|m| m.get("doom")).cloned().unwrap();
    let race = |s: &Session| arr(doom(s).get("ending").unwrap(), "races").iter().find(|r| text(r, "key") == "carcosa").map(|r| (text(r, "label"), text(r, "none")));
    let load = |raised| {
        let st = ffh_play::stage::corruption(&dir.0, raised).expect("staged");
        let (bytes, sidecar) = ffh_play::save::read_bundle(std::path::Path::new(&text(&st, "save"))).unwrap();
        let opts = SessionOptions { journal: false, ..SessionOptions::default() };
        (Session::load(&bytes, sidecar.as_ref(), Arc::new(AdvisorAnswerer), opts).unwrap(), UnitId(st.get("champion").and_then(Json::as_i64).unwrap() as u32))
    };
    let (mut s, champion) = load(false);
    let r = s.query(&Query::Group { units: vec![champion] }).unwrap();
    let orders: Vec<Json> = arr(&r, "actions").iter().filter(|a| text(a, "kind") == "doom").cloned().collect();
    assert_eq!(orders.iter().map(|a| text(a, "label")).collect::<Vec<_>>(), ["Restore seal (3 turns)", "Corrupt seal (3 turns)"]);
    assert!(text(&orders[1], "help").starts_with("Your reward: ") && text(&orders[1], "help").contains("A Great Bard."), "{}", orders[1]);
    assert!(!text(&orders[0], "help").contains("Great Bard"));
    let j = doom(&s);
    let slot = |t: i64| arr(&j, "slots").iter().find(|x| x.get("threshold").and_then(Json::as_i64) == Some(t)).cloned().unwrap();
    assert!(flag(&slot(30), "corrupted") && text(&slot(30), "defiled").ends_with("A Great Bard.") && !flag(&slot(20), "corrupted"));
    assert!(flag(&slot(40), "corrupts"));
    assert_eq!(race(&s), Some(("The Raising of Carcosa".to_string(), "Corrupted seals in the world: 1 of 2.".to_string())));
    let (h, ritual) = (s.human, s.g.carcosa_ritual().unwrap());
    let capital = s.g.players[h].capital_city.unwrap();
    let why = |s: &Session| s.g.city_create_refusal(capital, ritual, false, false).map(|r| ffh_play::view::refusal::create_refusal_text(&s.g, capital, ritual, r));
    assert_eq!(why(&s).as_deref(), Some("Corrupted seals in the world: 1 of 2."));
    for slot in s.g.doom.slots.iter_mut().filter(|x| x.threshold == 20) {
        slot.corrupted = true;
    }
    assert_eq!(why(&s), None);
    let (s, _) = load(true);
    assert_eq!(race(&s), None);
    assert_eq!(why(&s).as_deref(), Some("Carcosa has risen."));
}
