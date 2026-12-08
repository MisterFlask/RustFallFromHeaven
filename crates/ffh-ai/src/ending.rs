//! The Armageddon ending (docs/ARMAGEDDON_ENDING.md; docs/AI.md, "The Armageddon ending"): what
//! a civilization does once the counter has reached 100. Given with the rules, not measured
//! (docs/AI.md, "How AI changes are checked": a rules change gets something reasonable).
//!
//! Each civilization has a [`Stance`]: it holds a lifeboat and keeps it, it seeks one, or (the
//! Infernals, a civilization of Hyborem's Contract) it wants no lifeboat in a mortal's hands when
//! the timer runs out: it razes the lifeboats it takes and guards Carcosa, which cannot be razed.
//! The stance feeds the machinery that already stops a rival near victory (`victory::plan`'s
//! rival: the wars, the refused peace, the campaign's target) and adds what that lacks: the
//! lifeboat's guard, what to do with a captured lifeboat, and the demonic side razing its own.

use ffh_core::game::Game;
use ffh_core::ids::*;

/// What player `p` is doing about the ending.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stance {
    /// No Armageddon yet, or nothing to win (a vassal, the barbarians, no city).
    None,
    /// Our team (or a vassal of it) holds a lifeboat: keep it.
    Hold,
    /// We can win by holding one and hold none: take one.
    Seek,
    /// We win only when none stands: raze them.
    Destroy,
}

/// Campaign value of a lifeboat for a civilization that needs it: above any other city.
const LIFEBOAT_VALUE: i32 = 6000;
/// Extra defenders a held lifeboat keeps.
const LIFEBOAT_GUARD: i32 = 3;
/// How far from our cities a lifeboat may be and still be a campaign target.
pub const REACH: i32 = 40;
/// Our power against a holder's defense, in percent of ours: we go to war for a lifeboat unless
/// the holder is more than this much stronger (with nothing else to win, the bar is low).
pub const WAR_RATIO: i64 = 400;

/// Is `p` one that wins only the demonic way?
fn demonic_only(g: &Game, p: PlayerId) -> bool {
    let s = g.player_sides(p);
    s.demonic && !s.mortal
}

/// The standing lifeboats' cities with the team each counts for (none: the neutral garrison).
fn lifeboats(g: &Game) -> Vec<(CityId, Option<TeamId>)> {
    g.lifeboats_standing().iter().filter_map(|l| g.map.plots[l.plot].plot_city.filter(|&c| g.cities.contains(c)).map(|c| (c, g.lifeboat_holder(l.plot)))).collect()
}

pub fn stance(g: &Game, p: PlayerId) -> Stance {
    if !g.armageddon_began() {
        return Stance::None;
    }
    let pl = &g.players[p];
    if !pl.alive || g.player_is_barbarian(p) || pl.cities.is_empty() || g.team_is_a_vassal(pl.team) {
        return Stance::None;
    }
    let sides = g.player_sides(p);
    if !sides.mortal {
        return if sides.demonic { Stance::Destroy } else { Stance::None };
    }
    if lifeboats(g).iter().any(|&(_, holder)| holder == Some(pl.team)) {
        Stance::Hold
    } else {
        Stance::Seek
    }
}

/// The lifeboats `p` wants taken: for a seeker every one it does not hold; for the demonic side
/// those not already in the hands of a civilization that will raze its own.
pub fn targets(g: &Game, p: PlayerId) -> Vec<CityId> {
    let st = stance(g, p);
    if !matches!(st, Stance::Seek | Stance::Destroy) {
        return Vec::new();
    }
    let team = g.players[p].team;
    lifeboats(g)
        .into_iter()
        .filter(|&(c, holder)| holder != Some(team) && g.players[g.cities[c].owner].team != team)
        .filter(|&(c, _)| st != Stance::Destroy || !demonic_only(g, g.cities[c].owner))
        .map(|(c, _)| c)
        .collect()
}

/// Is city `c` a lifeboat `p` wants taken?
pub fn is_target(g: &Game, p: PlayerId, c: CityId) -> bool {
    g.armageddon_began() && g.city_is_lifeboat(c) && targets(g, p).contains(&c)
}

/// The civilization to go to war with for its lifeboat: the owner of the target nearest our
/// cities (ties to the lower city id). None while the only targets are the neutral garrison's.
pub fn rival(g: &Game, p: PlayerId) -> Option<PlayerId> {
    let ours: Vec<(i32, i32)> = g.players[p].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y)).collect();
    let team = g.players[p].team;
    targets(g, p)
        .into_iter()
        .filter(|&c| !g.player_is_barbarian(g.cities[c].owner) && !g.teams[g.players[g.cities[c].owner].team].vassal[team])
        .filter_map(|c| ours.iter().map(|&(x, y)| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y)).min().map(|d| (d, c)))
        .min()
        .map(|(_, c)| g.cities[c].owner)
}

/// Extra campaign value of city `c` for `p`.
pub fn city_bonus(g: &Game, p: PlayerId, c: CityId) -> i32 {
    if is_target(g, p, c) {
        LIFEBOAT_VALUE
    } else {
        0
    }
}

/// Extra defenders city `c` keeps: a lifeboat its owner holds on to, or Carcosa in the demonic
/// side's hands (it cannot be razed, so they win only by keeping it from the mortals).
pub fn guard(g: &Game, c: CityId) -> i32 {
    if !g.armageddon_began() || !g.city_is_lifeboat(c) {
        return 0;
    }
    let st = stance(g, g.cities[c].owner);
    if st == Stance::Hold || (st == Stance::Destroy && g.city_raze_protected(c)) {
        LIFEBOAT_GUARD
    } else {
        0
    }
}

/// A captured lifeboat: razed by the demonic side (but Carcosa, which nobody can raze), kept by
/// everyone else. None for another city.
pub fn raze_captured(g: &Game, p: PlayerId, c: CityId) -> Option<bool> {
    if !g.armageddon_began() || !g.city_is_lifeboat(c) || g.player_is_barbarian(p) {
        return None;
    }
    Some(demonic_only(g, p) && !g.city_raze_protected(c))
}

/// The demonic side razes the lifeboats it holds once no other is left to take: they are its
/// own cities until then. (A lifeboat it could not raze when it fell is razed here too.)
pub fn raze_own(g: &mut Game, p: PlayerId) {
    if stance(g, p) != Stance::Destroy || !targets(g, p).is_empty() {
        return;
    }
    for c in g.players[p].cities.clone() {
        if g.cities.contains(c) && g.city_is_lifeboat(c) && g.player_raze_own_refusal(p, c).is_none() {
            crate::trace!(g, p, "the ending: razing our lifeboat {}", g.cities[c].name);
            g.tel_decision(p, "ending", "raze_own", "city", c.0 as i64, String::new);
            g.player_raze_own(p, c);
        }
    }
}

/// One line for traces.
pub fn describe(g: &Game, p: PlayerId) -> String {
    let names: Vec<&str> = targets(g, p).into_iter().map(|c| g.cities[c].name.as_str()).collect();
    format!("the ending: {:?}, {} turns left, targets {:?}, rival {:?}", stance(g, p), g.armageddon_turns_left().unwrap_or(0), names, rival(g, p).map(|q| q.0))
}

/// Attackers production builds toward for a lifeboat (the campaign's cap is 16 against a
/// civilization's city, 10 against a barbarian town).
pub const FORCE_CAP: i32 = 30;

/// Does `p` build an army for the ending: it has a lifeboat to take (or raze)?
pub fn musters(g: &Game, p: PlayerId) -> bool {
    !targets(g, p).is_empty()
}
