//! The Armageddon ending (docs/ARMAGEDDON_ENDING.md; docs/AI.md, "The Armageddon ending"): what
//! a civilization does once Armageddon has begun, or the Endless Winter has. Given with the rules, not measured
//! (docs/AI.md, "How AI changes are checked": a rules change gets something reasonable).
//!
//! Each civilization has a [`Stance`]: it holds a lifeboat and keeps it, it seeks one, or (the
//! Infernals, a civilization of Hyborem's Contract) it wants no lifeboat in a mortal's hands when
//! the timer runs out: it razes the lifeboats it takes and guards Carcosa, which cannot be razed.
//! The stance feeds the machinery that already stops a rival near victory (`victory::plan`'s
//! rival: the wars, the refused peace, the campaign's target) and adds what that lacks: the
//! lifeboat's guard, what to do with a captured lifeboat, and the demonic side razing its own.
//!
//! **The Endless Winter** ([`throne`]) beats every other way to win, so while the Illians hold the
//! city where Auric ascended and he lives, that city is everyone's first target, a lifeboat's
//! holder's and the demonic side's too: worth [`THRONE_VALUE`], its owner the rival to stop when it
//! is within reach, peace wanted with everyone else meanwhile ([`truce`]; a lifeboat's holder likewise), and razed when taken
//! (which ends the winter). The Illians guard it ([`THRONE_GUARD`]) and bring Auric home for the
//! end (`civs::illians`). Nobody hunts Auric himself.
//!
//! **Under way** ([`under_way`]): everyone sees Ascension, the Tower of Mastery and the final Altar being
//! built, and the timer leaves time to answer. Ascension beats every other way to win, so its city
//! is everyone's target at once. A wonder's is one for the demonic side and for a seeker, after the
//! lifeboats that stand: the war begun now finds the lifeboat finished, and worth holding.

use ffh_core::ffh::rituals::Ritual;
use ffh_core::game::Game;
use ffh_core::ids::*;

/// What player `p` is doing about the ending.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stance {
    /// No Armageddon yet, or nothing to win (a vassal, the barbarians, no city).
    None,
    /// Our team (or a vassal of it) holds a lifeboat, or the Endless Winter: keep it.
    Hold,
    /// We can win by holding one and hold none: take one.
    Seek,
    /// We win only when none stands: raze them.
    Destroy,
}

/// Campaign value of a lifeboat for a civilization that needs it: above any other city.
const LIFEBOAT_VALUE: i32 = 6000;
/// Campaign value of a city still building a lifeboat wonder: above other cities, below a lifeboat.
const WONDER_UNDER_WAY_VALUE: i32 = 3000;
/// Campaign value of the Endless Winter's city: above any lifeboat.
const THRONE_VALUE: i32 = 12000;
/// Extra defenders the Endless Winter's holder keeps in its city.
const THRONE_GUARD: i32 = 5;
/// How far (from our cities to the owner's, over land) the winter's city may be for its owner to
/// be the rival we go to war with (`diplomacy::victory_target`'s reach); or an army can be shipped to it.
const THRONE_REACH: i32 = 20;
/// Extra defenders a held lifeboat keeps.
const LIFEBOAT_GUARD: i32 = 3;
/// How far from our cities a lifeboat may be and still be a campaign target.
pub const REACH: i32 = 40;
/// Our power against a holder's defense, in percent of ours: we go to war for a lifeboat unless
/// the holder is more than this much stronger (with nothing else to win, the bar is low).
pub const WAR_RATIO: i64 = 400;
/// The longest a civilization prepares its war on the Endless Winter's holder before declaring it,
/// ready or not, in turns (40 for any other war): the winter's clock is 33 turns at Quick.
pub const THRONE_WAIT: i32 = 12;

/// Is `p` one that wins only the demonic way?
fn demonic_only(g: &Game, p: PlayerId) -> bool {
    let s = g.player_sides(p);
    s.demonic && !s.mortal
}

/// The standing lifeboats' cities with the team each counts for (none: the neutral garrison).
fn lifeboats(g: &Game) -> Vec<(CityId, Option<TeamId>)> {
    g.lifeboats_standing().iter().filter_map(|l| g.map.plots[l.plot].plot_city.filter(|&c| g.cities.contains(c)).map(|c| (c, g.lifeboat_holder(l.plot)))).collect()
}

/// Is there an ending to play for: Armageddon has begun, or the Endless Winter runs (on a clock of its
/// own, whatever the Armageddon events do)?
pub fn under_an_ending(g: &Game) -> bool {
    g.armageddon_began() || g.winter().is_some()
}

/// The city of the Endless Winter `p` wants taken, from the Ascension on: another team would
/// win by it, or it is Auric's own civilization's to win back.
pub fn throne(g: &Game, p: PlayerId) -> Option<CityId> {
    if !wants_to_win(g, p) {
        return None;
    }
    let c = g.winter_city()?;
    let team = g.players[p].team;
    let theirs = g.winter_holder().is_some_and(|t| t != team);
    let lost = g.players[g.winter_player()?].team == team && g.player_sides(p).mortal;
    ((theirs || lost) && g.players[g.cities[c].owner].team != team).then_some(c)
}

/// The cities building a ritual that decides the ending which `p` wants stopped or taken, Ascension's
/// first, then in city order: another team's that can win by it.
fn under_way(g: &Game, p: PlayerId) -> Vec<CityId> {
    let st = stance(g, p);
    if st == Stance::None {
        return Vec::new();
    }
    let team = g.players[p].team;
    let wonders = matches!(st, Stance::Seek | Stance::Destroy);
    let mut out: Vec<(bool, CityId)> = Vec::new();
    for c in g.cities.ids() {
        let owner = g.cities[c].owner;
        if g.players[owner].team == team || demonic_only(g, owner) {
            continue;
        }
        let Some(r) = g.city_ending_ritual(c) else { continue };
        let wonder = matches!(r, Ritual::Building(_));
        // (A vassal's Ascension wins nothing; its lifeboat is its master's.)
        if if wonder { wonders } else { wants_to_win(g, owner) } {
            out.push((wonder, c));
        }
    }
    out.sort();
    out.into_iter().map(|(_, c)| c).collect()
}

/// Alive, with a city, and nobody's vassal; not the barbarians.
fn wants_to_win(g: &Game, p: PlayerId) -> bool {
    let pl = &g.players[p];
    pl.alive && !g.player_is_barbarian(p) && !pl.cities.is_empty() && !g.team_is_a_vassal(pl.team)
}

pub fn stance(g: &Game, p: PlayerId) -> Stance {
    let pl = &g.players[p];
    if !under_an_ending(g) || !wants_to_win(g, p) {
        return Stance::None;
    }
    // (Before Armageddon only the Endless Winter can be held, and only its city is a target.)
    if !g.armageddon_began() {
        return if g.winter_holder() == Some(pl.team) { Stance::Hold } else { Stance::None };
    }
    let sides = g.player_sides(p);
    if !sides.mortal {
        return if sides.demonic { Stance::Destroy } else { Stance::None };
    }
    if g.winter_holder() == Some(pl.team) || lifeboats(g).iter().any(|&(_, holder)| holder == Some(pl.team)) {
        Stance::Hold
    } else {
        Stance::Seek
    }
}

/// The cities `p` wants taken: the Endless Winter's first ([`throne`]), those with one under way
/// last ([`under_way`]); between them, of the lifeboats, for
/// a seeker every one it does not hold, and for the demonic side those not already in the hands of
/// a civilization that will raze its own.
pub fn targets(g: &Game, p: PlayerId) -> Vec<CityId> {
    let st = stance(g, p);
    let throne = throne(g, p);
    if !matches!(st, Stance::Seek | Stance::Destroy) {
        return throne.into_iter().chain(under_way(g, p)).collect();
    }
    let team = g.players[p].team;
    let boats = lifeboats(g)
        .into_iter()
        .filter(|&(c, holder)| holder != Some(team) && g.players[g.cities[c].owner].team != team)
        .filter(|&(c, _)| st != Stance::Destroy || !demonic_only(g, g.cities[c].owner))
        .map(|(c, _)| c)
        .filter(|&c| Some(c) != throne);
    let mut out: Vec<CityId> = throne.into_iter().chain(boats).collect();
    for c in under_way(g, p) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Is city `c` one `p` wants taken ([`targets`])?
pub fn is_target(g: &Game, p: PlayerId, c: CityId) -> bool {
    under_an_ending(g) && (g.city_is_lifeboat(c) || g.winter_city() == Some(c) || g.city_ending_ritual(c).is_some()) && targets(g, p).contains(&c)
}

/// The owner of the Endless Winter's city, when `p` wants it taken and can reach its owner.
fn throne_rival(g: &Game, p: PlayerId) -> Option<PlayerId> {
    let owner = g.cities[throne(g, p)?].owner;
    let near = || crate::diplomacy::reach_distance(g, g.players[p].team, g.players[owner].team).is_some_and(|d| d <= THRONE_REACH) || crate::naval::amphibious_city(g, p, owner).is_some();
    (!g.player_is_barbarian(owner) && near()).then_some(owner)
}

/// Does `p` want peace with team `enemy` to be free for the war the ending calls for: on the Endless
/// Winter's holder, else on the [`rival`] whose lifeboat it needs, when it fights that war or could
/// begin it now? An enemy that owns a target itself is no distraction, nor is the master of one that
/// does (peace with it ends the war with its vassals too).
pub fn truce(g: &Game, p: PlayerId, enemy: TeamId) -> bool {
    let theirs = |q: PlayerId| {
        let t = g.players[q].team;
        t == enemy || g.teams[t].vassal[enemy] || g.teams[enemy].vassal[t]
    };
    if let Some(q) = throne_rival(g, p) {
        return !theirs(q);
    }
    rival(g, p).is_some_and(|q| !theirs(q) && !targets(g, p).into_iter().any(|c| theirs(g.cities[c].owner)) && crate::diplomacy::ending_war(g, p, q))
}

/// Can `p` still win the ending, as a vassal could not? Then it becomes nobody's vassal, however badly
/// its war goes: a vassal loses as surely as the dead do, and its lifeboat counts for its master.
pub fn stays_free(g: &Game, p: PlayerId) -> bool {
    stance(g, p) != Stance::None || throne(g, p).is_some()
}

/// Would team `enemy` win as things stand, `p` losing: by the Endless Winter, or, for the demonic side,
/// which wins only when none stands, by a lifeboat of its own? Then `p` makes no peace
/// with it: however badly the war goes, peace loses the game.
pub fn no_peace(g: &Game, p: PlayerId, enemy: TeamId) -> bool {
    if throne(g, p).is_some() {
        return g.winter_holder() == Some(enemy);
    }
    // (A vassal's war ends with its master's.)
    let bloc = g.team_bloc_leader(enemy);
    stance(g, p) == Stance::Destroy && targets(g, p).into_iter().any(|c| g.city_is_lifeboat(c) && g.team_bloc_leader(g.players[g.cities[c].owner].team) == bloc)
}

/// The teams the demonic side declares war on now, with no war prepared first: it loses while any
/// lifeboat stands. The Sheaim: every owner of one they want gone ([`targets`]) that they can declare on, one
/// war at a time or not. The others, who are too small for that: one, the [`rival`], while they fight no owner
/// of one. None while the Endless Winter's city comes first ([`throne`]).
pub fn wars_now(g: &Game, p: PlayerId) -> Vec<TeamId> {
    if stance(g, p) != Stance::Destroy || throne(g, p).is_some() {
        return Vec::new();
    }
    let team = g.players[p].team;
    let mut owners: Vec<TeamId> = targets(g, p)
        .into_iter()
        .filter(|&c| g.city_is_lifeboat(c) && !g.player_is_barbarian(g.cities[c].owner))
        .map(|c| g.players[g.cities[c].owner].team)
        .collect();
    owners.sort();
    owners.dedup();
    if g.player_get_civilization_type(p) != g.d.ty::<ffh_data::CivilizationType>("CIVILIZATION_SHEAIM") {
        if owners.iter().any(|&t| g.at_war(team, t)) {
            return Vec::new();
        }
        let first = rival(g, p).map(|q| g.players[q].team);
        owners.retain(|&t| Some(t) == first);
    }
    owners.retain(|&t| g.team_can_declare_war(team, t));
    owners
}

/// The civilization to go to war with for the ending: the Endless Winter's within reach; else the
/// owner of the target nearest our cities and wild gates (ties to the lower city id). None while the only targets
/// are the neutral garrison's.
pub fn rival(g: &Game, p: PlayerId) -> Option<PlayerId> {
    if let Some(q) = throne_rival(g, p) {
        return Some(q);
    }
    let gates = g.wild_gates.iter().filter(|w| w.owner == p).map(|w| g.map.xy(w.plot));
    let ours: Vec<(i32, i32)> = g.players[p].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y)).chain(gates).collect();
    let team = g.players[p].team;
    // (A lifeboat that stands, or Ascension under way, before a wonder still being built.)
    targets(g, p)
        .into_iter()
        .filter(|&c| !g.player_is_barbarian(g.cities[c].owner) && !g.teams[g.players[g.cities[c].owner].team].vassal[team])
        .filter_map(|c| ours.iter().map(|&(x, y)| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y)).min().map(|d| (wonder_only(g, c), d, c)))
        .min()
        .map(|(_, _, c)| g.cities[c].owner)
}

/// Is `c` a target only for the lifeboat wonder it is still building?
fn wonder_only(g: &Game, c: CityId) -> bool {
    !g.city_is_lifeboat(c) && g.winter_city() != Some(c) && matches!(g.city_ending_ritual(c), Some(Ritual::Building(_)))
}

/// Extra campaign value of city `c` for `p`.
pub fn city_bonus(g: &Game, p: PlayerId, c: CityId) -> i32 {
    if throne(g, p) == Some(c) {
        THRONE_VALUE
    } else if is_target(g, p, c) {
        if wonder_only(g, c) { WONDER_UNDER_WAY_VALUE } else { LIFEBOAT_VALUE }
    } else {
        0
    }
}

/// Extra defenders city `c` keeps: the Endless Winter's in its holder's hands; a lifeboat its owner holds on to, or Carcosa in the demonic
/// side's hands (it cannot be razed, so they win only by keeping it from the mortals).
pub fn guard(g: &Game, c: CityId) -> i32 {
    if g.winter_city() == Some(c) && g.winter_holder() == Some(g.players[g.cities[c].owner].team) {
        return THRONE_GUARD;
    }
    if !g.city_is_lifeboat(c) {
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
/// everyone else. The Endless Winter's city, no lifeboat itself: razed by everyone but Auric's
/// own civilization, unless it holds a True Wonder. None for another city.
pub fn raze_captured(g: &Game, p: PlayerId, c: CityId) -> Option<bool> {
    if g.winter_city() == Some(c) && !g.city_is_lifeboat_site(c) && !g.player_is_barbarian(p) {
        let ours = g.winter_player().is_some_and(|q| g.players[q].team == g.players[p].team);
        return Some(!ours && g.cities[c].wonder.is_none());
    }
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
