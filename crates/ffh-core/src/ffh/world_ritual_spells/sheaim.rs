//! The Sheaim's world spell (docs/CARDS.md, "World rituals"; docs/PORTING.md, "Changes from FFH2"):
//! **Worldbreak** opens a wild gate (`ffh::wild_gate`) in a city with the Ashen Veil that the
//! caster's team has revealed, whoever owns it.

use crate::ffh::dispatch::*;
use crate::ffh::pycall::PyCall;
use crate::ffh::wild_gate::WildGateKind;
use crate::game::Game;
use crate::ids::*;
use crate::structs::SpellTarget;
use ffh_data::*;

/// `PyResult` functions.
pub fn find_spell(name: &str) -> Option<SpellFn> {
    (name == "spellWorldbreak").then_some(spell_worldbreak as SpellFn)
}

/// `py_targets` functions.
pub fn find_targets(name: &str) -> Option<TargetsFn> {
    (name == "targetsWorldbreak").then_some(targets_worldbreak as TargetsFn)
}

/// May player `p` open a wild gate on `t`: a revealed city with the Ashen Veil and no wild gate?
pub fn worldbreak_ok(g: &Game, p: PlayerId, t: PlotIdx) -> bool {
    let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
    let plot = &g.map.plots[t];
    plot.plot_city.is_some_and(|c| g.cities[c].has_religion[veil]) && plot.revealed[g.players[p].team] && g.wild_gate_at(t).is_none()
}

/// The cities where player `p` may open a wild gate, by their plots, in plot order.
pub fn worldbreak_targets(g: &Game, p: PlayerId) -> Vec<PlotIdx> {
    let mut out: Vec<PlotIdx> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).filter(|&t| worldbreak_ok(g, p, t)).collect();
    out.sort();
    out
}

/// `targetsWorldbreak(pCaster)`.
fn targets_worldbreak(g: &Game, caster: UnitId, _call: &PyCall) -> Vec<SpellTarget> {
    worldbreak_targets(g, g.units[caster].owner).into_iter().map(SpellTarget::Plot).collect()
}

/// `spellWorldbreak(pCaster)`.
fn spell_worldbreak(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(SpellTarget::Plot(t)) = g.spell_target else { return };
    let p = g.units[caster].owner;
    if worldbreak_ok(g, p, t) {
        g.open_wild_gate(p, t, WildGateKind::Cult);
    }
}
