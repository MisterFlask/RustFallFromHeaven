//! The decks in the views (docs/CARDS.md): the card a great person holds ([`card_json`]), the
//! targets of a spell cast at a distance ([`targets_json`]) and the Armageddon events as the human
//! knows them ([`doom_json`]).

use ffh_core::deck::doom::DoomState;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

use crate::command::TargetRef;
use crate::json::Json;
use crate::names;
use crate::view::Viewer;

/// A spell's target kind as the protocol names it (`target_kind`).
pub fn target_kind_name(k: SpellTargetKind) -> &'static str {
    match k {
        SpellTargetKind::Plot => "plot",
        SpellTargetKind::City => "city",
        SpellTargetKind::Unit => "unit",
        SpellTargetKind::Player => "player",
        SpellTargetKind::Choice => "choice",
    }
}

/// Whether target `t` is of kind `k`.
pub fn target_is_kind(t: SpellTarget, k: SpellTargetKind) -> bool {
    matches!(
        (t, k),
        (SpellTarget::Plot(_), SpellTargetKind::Plot)
            | (SpellTarget::City(_), SpellTargetKind::City)
            | (SpellTarget::Unit(_), SpellTargetKind::Unit)
            | (SpellTarget::Player(_), SpellTargetKind::Player)
            | (SpellTarget::Choice(_), SpellTargetKind::Choice)
    )
}

/// The plot target `t` stands on (a plot, a city's plot, a unit's plot), for the map pick; `None`
/// for a player or a choice.
pub fn target_plot(g: &Game, t: SpellTarget) -> Option<(i32, i32)> {
    match t {
        SpellTarget::Plot(p) => Some(g.map.xy(p)),
        SpellTarget::City(c) => g.cities.get(c).map(|city| (city.x, city.y)),
        SpellTarget::Unit(u) => g.units.get(u).map(|unit| (unit.x, unit.y)),
        SpellTarget::Player(_) | SpellTarget::Choice(_) => None,
    }
}

/// The plot a target of `spell` is picked on: [`target_plot`], or for a choice that is an option
/// on a plot (Wellspring's mana) that plot (`Game::spell_choice_plot`).
fn choice_or_target_plot(g: &Game, spell: SpellType, t: SpellTarget) -> Option<(i32, i32)> {
    match t {
        SpellTarget::Choice(i) => g.spell_choice_plot(spell, i).map(|q| g.map.xy(q)),
        _ => target_plot(g, t),
    }
}

/// The info table a choice spell's options are entries of: the kind its `py_target_label` names
/// with `labelInfo(pCaster, iChoice, 'TraitType')` (docs/CARDS.md, section 3).
pub fn choice_kind(d: &GameData, spell: SpellType) -> Option<String> {
    let call = ffh_core::ffh::pycall::PyCall::parse(&d.spells[spell].py_target_label)?;
    (call.name == "labelInfo").then(|| call.str_arg(2).map(str::to_string)).flatten()
}

/// The targets of `spell` for `caster`, as an action carries them: each `{target, at, label}`,
/// `target` the `cast_at` command's form, `at` the plot `[x, y]` it is picked on (null for a
/// player or a choice not on a plot; Wellspring's choices are each a plot's option, picked on the
/// map then from a list), `label` its name; a choice that is an info table's entry adds `info`:
/// `[kind, index]`, whose help the client shows; a target the client asks about before the cast
/// adds `confirm: {title, text, ok}` ([`crate::view::rituals::target_confirm`]).
pub fn targets_json(v: &Viewer, caster: UnitId, spell: SpellType, targets: &[SpellTarget]) -> Json {
    let g = v.g;
    let kind = choice_kind(g.d, spell);
    Json::Arr(
        targets
            .iter()
            .map(|&t| {
                let mut j = crate::jobj! {
                    "target" => TargetRef::of(g, t).to_json(),
                    "at" => choice_or_target_plot(g, spell, t).map(|(x, y)| crate::jarr![x, y]),
                    "label" => names::resolve_keys(g.d, &g.spell_target_label(caster, spell, t)).into_owned(),
                };
                if let (SpellTarget::Choice(i), Some(k)) = (t, kind.as_deref()) {
                    j.set("info", crate::jarr![k, i]);
                }
                // The question asked before the cast (Name the Tithe: the war it declares).
                if let Some(c) = crate::view::rituals::target_confirm(g, v.h, spell, t) {
                    j.set("confirm", c);
                }
                j
            })
            .collect(),
    )
}

/// The Armageddon events as the human knows them (`me.doom`): null before the deal or with the
/// counter off; else `{counter, slots, tally, calc, reminders, ending}`. Each slot is `{threshold,
/// state}` with `state` `hidden` (to come, not known), `seen` (to come, and the human knows it:
/// `doom_slot_known`), `running`, `cleansed`, `failed`, or `none` (no event at this threshold). Of
/// an event the human knows: `card` (its key), `name`, `help` (what happens when it starts),
/// `cleansed`, `failed` and `defiled` (what each does), `kill` (it is cleansed by a kill), `site`
/// and its `x`, `y`. Of a running one, `turns_left` and `acts` (who cleanses or defiles it:
/// `{who, defile, left}`); of one that has ended, `by` (who did it, or null).
/// `tally`: `{cleansed, failed, events, line}`, `line` what averting Armageddon takes; `calc`: the
/// counter's change a turn, worked out (`Game::doom_clock_calc`); `reminders`: the keywords' boxes.
pub fn doom_json(v: &Viewer) -> Json {
    let g = v.g;
    let mut j = doom_json_for(g, Some(v.h), |i| v.reveal || g.doom_slot_known(v.h, i));
    if j != Json::Null {
        // The ending (docs/ARMAGEDDON_ENDING.md): the timer, the lifeboats, how the human wins.
        j.set("ending", crate::view::armageddon::ending_json(v));
    }
    j
}

/// What averting Armageddon takes, or that it cannot be averted any more; empty with no final event.
fn averted_line(g: &Game) -> String {
    let (cleansed, _) = g.doom_tally();
    let (events, needed) = (g.doom_events(), g.doom_needed());
    if g.doom_averted() {
        "Armageddon is averted.".to_string()
    } else if g.doom_locked() {
        "Armageddon can no longer be averted.".to_string()
    } else if cleansed >= needed {
        "To avert Armageddon: restore the last seal.".to_string()
    } else {
        format!("To avert Armageddon: restore {needed} of {events} seals, then the last seal.")
    }
}

/// Which cities of `p` slot `i`'s running event has named (`Your cities at risk: Torrolerial.`);
/// `None` for an event that names none.
fn at_risk(g: &Game, p: PlayerId, i: usize) -> Option<String> {
    use ffh_core::deck::doom_cards::{SKY_FALLS, SUNDERING, VOLCANIC_SPRING};
    let s = &g.doom.slots[i];
    let (c, _) = g.doom_slot_card(i).filter(|(c, _)| s.running() && [SKY_FALLS, SUNDERING, VOLCANIC_SPRING].contains(&c.key))?;
    // (The Volcanic Spring names hills: the cities whose work radius they are in.)
    let range = if c.key == VOLCANIC_SPRING { 3 } else { 0 };
    let near = |c: ffh_core::ids::CityId| {
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        s.targets.iter().any(|&t| {
            let (tx, ty) = g.map.xy(ffh_core::ids::PlotIdx(t as u32));
            g.plot_distance(x, y, tx, ty) <= range
        })
    };
    let names: Vec<String> = g.players[p].cities.iter().copied().filter(|&c| near(c)).map(|c| crate::view::city_name(g, c)).collect();
    Some(if names.is_empty() { "None of your cities is at risk.".to_string() } else { format!("Your cities at risk: {}.", names.join(", ")) })
}

/// The golden age `p` gets for ending an event in `end` itself (`Game::doom_end_golden_age`), a line of
/// its own in the colour of a civilization's own rules; none for restoring the last seal, which ends the game.
fn golden_age_line(g: &Game, p: PlayerId, threshold: i32, end: DoomState) -> Option<String> {
    let over = end == DoomState::Cleansed && threshold == ffh_core::deck::doom::FINAL;
    if g.doom_end_golden_age(p) != Some(end) || over {
        return None;
    }
    let civ = names::text(g.d, &g.d.civilizations[g.player_get_civilization_type(p)?].short_description_key);
    Some(format!("[COLOR_CIV_RULE]{civ}: you get a golden age of {} turns.[COLOR_REVERT]", g.doom_golden_age_turns(p)))
}

/// What a follower of the Order gets for restoring slot `i`'s seal (`deck::doom::PROPHECY_TRAIT`), in the
/// same colour.
fn prophecy_line(g: &Game, p: PlayerId, i: usize, end: DoomState) -> Option<String> {
    if end != DoomState::Cleansed || !g.doom.slots[i].ordinary() || !g.player_follows_prophecy(p) {
        return None;
    }
    let (now, name) = (g.player_prophecies(p), names::display(g.d, g.d.t::<KeywordType>(PROPHECY_KEYWORD)));
    let before = if now > 0 { format!(" (now {now:+})") } else { String::new() };
    Some(format!("[COLOR_CIV_RULE]The Order: {name}, {:+}[ICON_HAPPY] in all your cities{before}, and a unit of the squad becomes a Hero.[COLOR_REVERT]", now + 1))
}

/// The keyword of [`prophecy_line`].
pub const PROPHECY_KEYWORD: &str = "KEYWORD_PROPHESIED_HEROES";

/// What breaking a seal adds to each of `p`'s Planar Gates (`Game::planar_gate_seal_gain`), in the same
/// colour: for the Sheaim, and whoever else holds a gate.
fn gate_line(g: &Game, p: PlayerId, end: DoomState) -> Option<String> {
    if end != DoomState::Failed || !(g.player_is_sheaim(p) || g.player_planar_gates(p) > 0) {
        return None;
    }
    let (charge, creatures) = g.planar_gate_seal_gain(p);
    Some(format!("[COLOR_CIV_RULE]Your Planar Gates: +{charge} charge per turn and +{creatures} creature each.[COLOR_REVERT]"))
}

/// What a seal's restorer or breaker gets of slot `i`'s event, but a golden age: what its card says for
/// a broken one (`_DEFILED`), and the research ([`Game::doom_end_research`]), worked out for `p` while
/// the seal can still end that way. Empty: nothing.
pub fn end_reward(g: &Game, p: Option<PlayerId>, i: usize, end: DoomState) -> String {
    let Some((c, _)) = g.doom_slot_card(i) else { return String::new() };
    let key = format!("TXT_KEY_{}_DEFILED", c.key);
    let card = Some(names::text(g.d, &key).to_string()).filter(|t| end == DoomState::Failed && *t != key);
    let research = match p.filter(|_| !g.doom.slots[i].ended()) {
        Some(p) => g.doom_end_research(p, i, end).map(|(tech, n)| format!("+{n}[ICON_RESEARCH] for {}.", names::text(g.d, &g.d.techs[tech].base.description))),
        None => (end == DoomState::Failed && c.breaks_for_research).then(|| format!("+{}[ICON_RESEARCH].", g.doom_seal_research(i))),
    };
    card.into_iter().chain(research).collect::<Vec<_>>().join("\n")
}

/// What corrupting a seal gives beside what breaking it does.
fn corruption_gift(g: &Game) -> String {
    let d = g.d;
    format!("A {}.", names::display(d, d.t::<UnitType>(ffh_core::deck::doom::CORRUPTION_GIFT)))
}

/// What corrupting slot `i`'s seal does to the civilization it brings (`doom_cards::CORRUPTED_TRAIT`).
fn corrupted_civ_line(g: &Game, i: usize) -> Option<String> {
    let civ = ffh_core::deck::doom_cards::seal_civ_type(g, i)?;
    let d = g.d;
    let name = names::text(d, &d.civilizations[civ].base.description);
    let (t, r) = (d.t::<TraitType>(ffh_core::deck::doom_cards::CORRUPTED_TRAIT), d.t::<ReligionType>(ffh_core::deck::doom::CORRUPTION_RELIGION));
    let (of, faith) = (names::display(d, t), names::display(d, r));
    // (An agnostic leader's civilization never has a state religion: the Republic of Ash.)
    let agnostic = d.leader_heads.keys().any(|l| d.civilizations[civ].leaders[l] && d.leader_heads[l].traits.iter().any(|&t| d.traits[t].agnostic));
    let happier = if agnostic { String::new() } else { format!(", and {:+}[ICON_HAPPY]/City while the {faith} are its state religion", d.traits[t].faith_happiness[r]) };
    Some(format!("The {name} gains the {of} trait: all its new units are Mutated{happier}. The {faith} spread to all its cities."))
}

/// That whoever breaks slot `i`'s seal may play its civilization (`Game::doom_offers_control`).
fn control_line(g: &Game, p: PlayerId, i: usize, end: DoomState) -> Option<String> {
    let civ = g.doom_offers_control(p, i).filter(|_| end == DoomState::Failed)?;
    let name = names::text(g.d, &g.d.civilizations[civ].base.description);
    Some(format!("You may play the {name} instead of your civilization, for the rest of the game."))
}

/// [`end_reward`] (and a corruptor's Great Bard) under its label, then the golden age, the gates' gain and the offer of the seal's civilization; `None`: nothing.
pub fn reward_lines(g: &Game, p: PlayerId, i: usize, end: DoomState) -> Option<String> {
    let gift = (end == DoomState::Failed && g.player_can_corrupt(p)).then(|| corruption_gift(g));
    let parts: Vec<String> = Some(end_reward(g, Some(p), i, end)).filter(|r| !r.is_empty()).into_iter().chain(gift).collect();
    let reward = (!parts.is_empty()).then(|| format!("Your reward: {}", parts.join(" ")));
    let corrupted = corrupted_civ_line(g, i).filter(|_| end == DoomState::Failed && g.player_can_corrupt(p));
    let lines: Vec<String> = reward.into_iter().chain(golden_age_line(g, p, g.doom.slots[i].threshold, end)).chain(prophecy_line(g, p, i, end)).chain(gate_line(g, p, end)).chain(corrupted).chain(control_line(g, p, i, end)).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// [`doom_json`] with `known(i)`: whether the viewer knows slot `i`'s event.
pub fn doom_json_with(g: &Game, known: impl Fn(usize) -> bool) -> Json {
    doom_json_for(g, None, known)
}

fn doom_json_for(g: &Game, viewer: Option<PlayerId>, known: impl Fn(usize) -> bool) -> Json {
    if !g.doom.dealt || g.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
        return Json::Null;
    }
    let d = g.d;
    let corrupts = viewer.is_some_and(|p| g.player_can_corrupt(p));
    let slots = g.doom.slots.iter().enumerate().map(|(i, s)| {
        let state = match s.state {
            DoomState::Waiting if s.card.is_none() && (known(i) || g.armageddon.reached || g.get_global_counter() >= s.threshold) => "none",
            DoomState::Waiting if s.card.is_some() && known(i) => "seen",
            DoomState::Waiting => "hidden",
            DoomState::Running => "running",
            DoomState::Cleansed => "cleansed",
            DoomState::Failed => "failed",
        };
        let mut j = crate::jobj! { "threshold" => s.threshold, "state" => state, "final" => s.threshold == ffh_core::deck::doom::FINAL };
        let Some((c, _)) = g.doom_slot_card(i).filter(|_| state != "hidden") else { return j };
        j.set("card", c.key);
        j.set("name", g.doom_slot_name(i));
        j.set("kill", c.kill);
        j.set("act_turns", g.doom_act_turns(i));
        for (field, suffix) in [("help", "HELP"), ("cleansed", "CLEANSED"), ("failed", "FAILED")] {
            j.set(field, names::text(d, &format!("TXT_KEY_{}_{suffix}", c.key)).to_string());
        }
        if let Some(line) = corrupted_civ_line(g, i).filter(|_| s.corrupted) {
            j.set("failed", format!("{}\n{line}", names::text(d, &format!("TXT_KEY_{}_FAILED", c.key))));
        }
        let gift = s.corrupted.then(|| corruption_gift(g));
        let reward = Some(end_reward(g, viewer, i, DoomState::Failed)).filter(|r| !r.is_empty());
        j.set("defiled", reward.into_iter().chain(gift).collect::<Vec<_>>().join(" "));
        j.set("corrupted", s.corrupted);
        j.set("corrupts", corrupts);
        if matches!(s.state, DoomState::Waiting | DoomState::Running) {
            for (field, end) in [("cleanse_reward", DoomState::Cleansed), ("defile_reward", DoomState::Failed)] {
                j.set(field, viewer.and_then(|p| reward_lines(g, p, i, end)));
            }
        }
        if let Some(site) = s.site {
            let (x, y) = g.map.xy(site);
            j.set("site", g.doom_site_name(i));
            j.set("place", g.doom_site_place(i));
            j.set("x", x);
            j.set("y", y);
        }
        match s.state {
            DoomState::Running => {
                j.set("turns_left", g.doom_turns_left(i));
                if let Some(line) = viewer.and_then(|p| at_risk(g, p, i)) {
                    j.set("risk", line);
                }
                let acts = s.acts.iter().filter(|a| g.units.contains(a.unit)).map(|a| {
                    let p = g.units[a.unit].owner;
                    crate::jobj! { "who" => crate::view::player_name(g, p), "defile" => a.defile, "corrupt" => a.defile && g.player_can_corrupt(p), "left" => a.left }
                });
                j.set("acts", Json::Arr(acts.collect()));
            }
            DoomState::Cleansed | DoomState::Failed => {
                j.set("by", s.by.map(|p| crate::view::player_name(g, p)));
            }
            DoomState::Waiting => {}
        }
        j
    });
    let calc = Json::Arr(g.doom_clock_calc().into_iter().map(Json::from).collect());
    // (Corrupt: for who can, and once somebody has.)
    let corrupt = (corrupts || g.doom_corrupted() > 0).then_some("KEYWORD_CORRUPT");
    let prophecy = viewer.is_some_and(|p| g.player_follows_prophecy(p)).then_some(PROPHECY_KEYWORD);
    let keys = ["KEYWORD_ARMAGEDDON_COUNTER", "KEYWORD_ARMAGEDDON_CARD", "KEYWORD_CLEANSE", "KEYWORD_DEFILE"].into_iter().chain(corrupt).chain(prophecy).chain(["KEYWORD_AVERTED"]);
    let reminders = crate::view::keywords::reminders(d, keys.map(|k| d.t::<KeywordType>(k)));
    let (cleansed, failed) = g.doom_tally();
    crate::jobj! {
        "counter" => g.get_global_counter(),
        "slots" => Json::Arr(slots.collect()),
        "tally" => crate::jobj! { "cleansed" => cleansed, "failed" => failed, "events" => g.doom_events(), "line" => averted_line(g) },
        "calc" => calc,
        "reminders" => reminders,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::setup::GameSetup;

    fn game() -> Game {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 3));
        g.game_init();
        g
    }

    fn slot<'a>(j: &'a Json, threshold: i64) -> &'a Json {
        j.get("slots").and_then(Json::as_arr).unwrap().iter().find(|s| s.get("threshold").and_then(Json::as_i64) == Some(threshold)).unwrap()
    }

    #[test]
    fn the_doom_slots_show_what_the_player_knows() {
        let mut g = game();
        g.doom.dealt = false;
        assert_eq!(doom_json_with(&g, |_| false), Json::Null, "nothing before the deal");
        g.doom_deal();
        let at = |g: &Game, t: i32| g.doom.slots.iter().position(|s| s.threshold == t).unwrap();
        let [i20, i30, i40, i50] = [20, 30, 40, 50].map(|t| at(&g, t));
        // The event at 20 cleansed, the one at 30 failed, the one at 40 under way, the one at 50 seen ahead.
        g.doom.slots[i20].state = DoomState::Cleansed;
        g.doom.slots[i20].by = Some(PlayerId(0));
        g.doom.slots[i30].state = DoomState::Failed;
        g.doom.slots[i40].state = DoomState::Running;
        g.doom.slots[i40].ends = Some(g.game_turn() + 4);
        let j = doom_json_with(&g, |i| i == i50);
        assert_eq!(j.get("slots").and_then(Json::as_arr).unwrap().len(), 9);
        for (t, state) in [(20, "cleansed"), (30, "failed"), (40, "running"), (50, "seen"), (60, "hidden"), (100, "hidden")] {
            let s = slot(&j, t);
            assert_eq!(s.get("state").and_then(Json::as_str), Some(state), "{t}");
            // A hidden slot says nothing of its event; a known one names it, its place and what it does.
            for field in ["name", "site", "place", "help", "cleansed", "failed", "defiled"] {
                let text = s.get(field).and_then(Json::as_str);
                assert_eq!(text.is_some_and(|x| !x.is_empty() && !x.contains("TXT_KEY")), state != "hidden", "{t} {field}: {text:?}");
            }
            assert_eq!(s.get("x").is_some(), state != "hidden");
        }
        assert_eq!(slot(&j, 40).get("turns_left").and_then(Json::as_i64), Some(5));
        assert!(slot(&j, 20).get("by").and_then(Json::as_str).is_some());
        let tally = j.get("tally").unwrap();
        assert_eq!(tally.get("cleansed").and_then(Json::as_i64), Some(1));
        assert_eq!(tally.get("failed").and_then(Json::as_i64), Some(1));
        let events = g.doom_events();
        assert_eq!(tally.get("line").and_then(Json::as_str), Some(format!("To avert Armageddon: restore {} of {events} seals, then the last seal.", events / 2 + 1).as_str()));
        g.doom_end_quietly(DoomState::Failed);
        assert_eq!(averted_line(&g), "Armageddon can no longer be averted.");
    }

    #[test]
    fn a_follower_of_the_order_reads_what_a_restored_seal_gives_it() {
        let mut g = game();
        let p = PlayerId(0);
        let i = g.doom.slots.iter().position(|s| s.ordinary() && s.card.is_some()).unwrap();
        assert!(!reward_lines(&g, p, i, DoomState::Cleansed).unwrap_or_default().contains("The Order"));
        g.players[p].state_religion_count = 1;
        g.player_set_last_state_religion(p, Some(g.d.t::<ReligionType>(ffh_core::deck::doom::PROPHECY_RELIGION)));
        let text = reward_lines(&g, p, i, DoomState::Cleansed).unwrap();
        assert!(text.contains("The Order: Prophesied Heroes, +1[ICON_HAPPY] in all your cities, and"), "{text}");
        let other = g.doom.slots.iter().rposition(|s| s.ordinary()).unwrap();
        (g.doom.slots[other].prophesied, g.doom.slots[other].by) = (true, Some(p));
        let text = reward_lines(&g, p, i, DoomState::Cleansed).unwrap();
        assert!(text.contains("+2[ICON_HAPPY] in all your cities (now +1), and"), "{text}");
        assert!(!reward_lines(&g, p, i, DoomState::Failed).unwrap_or_default().contains("The Order"));
    }
}
