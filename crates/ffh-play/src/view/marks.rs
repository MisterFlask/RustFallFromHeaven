//! The area effects and the tunnels as the human sees them (docs/CARDS.md, "Area effects"; the
//! Lanun's Raging Seas, the Khazad's Delve): the view's `area_effects` and `delves`, which the
//! renderers draw over the ground and the plot tooltip names (assets/app/marks.js).

use ffh_core::ids::*;
use ffh_core::structs::AreaEffectKind;

use crate::json::Json;
use crate::view::Viewer;

/// An effect's kind as the protocol names it, and as people do.
fn kind_names(kind: AreaEffectKind) -> (&'static str, &'static str) {
    match kind {
        AreaEffectKind::Blizzard => ("blizzard", "Blizzard"),
        AreaEffectKind::Storm => ("storm", "Storm"),
        AreaEffectKind::Fog => ("fog", "Fog"),
        AreaEffectKind::PillarOfDawn => ("pillar_of_dawn", "Pillar of Dawn"),
        AreaEffectKind::RagingSeas => ("raging_seas", "Raging Seas"),
    }
}

/// The plots within `radius` plots of `centre`.
fn area(v: &Viewer, centre: PlotIdx, radius: i32) -> Vec<PlotIdx> {
    let g = v.g;
    let (x, y) = g.map.xy(centre);
    let mut out = Vec::new();
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if let Some(q) = g.plot_xy(x, y, dx, dy) {
                let (qx, qy) = g.map.xy(q);
                if g.plot_distance(x, y, qx, qy) <= radius {
                    out.push(q);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `area_effects`: the effects that hold this turn which the human sees a plot of (or made), each
/// `{kind, label, owner, x, y, radius, turns_left, plots: [[x, y], ...]}` with the plots of it the
/// human has revealed.
pub fn area_effects(v: &Viewer) -> Json {
    let g = v.g;
    let turn = g.game_turn();
    let mut out = Vec::new();
    for e in g.area_effects.iter().filter(|e| e.until > turn) {
        let plots = area(v, e.plot, e.radius);
        if e.owner != v.h && !plots.iter().any(|&q| v.plot_visible(q)) {
            continue;
        }
        let (kind, label) = kind_names(e.kind);
        let (x, y) = g.map.xy(e.plot);
        let shown: Vec<Json> = plots.into_iter().filter(|&q| v.plot_revealed(q)).map(|q| {
            let (qx, qy) = g.map.xy(q);
            Json::Arr(vec![Json::from(qx), Json::from(qy)])
        }).collect();
        out.push(crate::jobj! {
            "kind" => kind,
            "label" => label,
            "owner" => e.owner,
            "x" => x,
            "y" => y,
            "radius" => e.radius,
            "turns_left" => e.until - turn,
            "plots" => Json::Arr(shown),
        });
    }
    out.extend(doom_marks(v));
    out.extend(wild_gate_marks(v));
    Json::Arr(out)
}

/// The running Armageddon events (docs/ARMAGEDDON_EVENTS.md) as `area_effects`: `doom_event` at its
/// site, with its turns left, and `doom_target` over the places it named that the human has revealed (they are
/// struck if it fails).
fn doom_marks(v: &Viewer) -> Vec<Json> {
    use ffh_core::deck::doom_cards::{SKY_FALLS, SUNDERING, VOLCANIC_SPRING};
    let g = v.g;
    let pair = |q: PlotIdx| {
        let (x, y) = g.map.xy(q);
        crate::jarr![x, y]
    };
    let mut out = Vec::new();
    for (i, s) in g.doom.slots.iter().enumerate().filter(|(_, s)| s.running()) {
        let (Some(site), Some(left), Some((c, _))) = (s.site, g.doom_turns_left(i), g.doom_slot_card(i)) else { continue };
        let mut mark = |kind: &str, at: PlotIdx, plots: Vec<Json>| {
            let (x, y) = g.map.xy(at);
            out.push(crate::jobj! {
                "kind" => kind, "label" => g.doom_slot_name(i), "owner" => Json::Null, "x" => x, "y" => y, "radius" => 0,
                "turns_left" => left, "plots" => Json::Arr(plots),
            });
        };
        mark("doom_event", site, vec![pair(site)]);
        if [SKY_FALLS, SUNDERING, VOLCANIC_SPRING].contains(&c.key) {
            let named: Vec<Json> = s.targets.iter().map(|&t| PlotIdx(t as u32)).filter(|&q| v.plot_revealed(q)).map(pair).collect();
            if !named.is_empty() {
                mark("doom_target", site, named);
            }
        }
    }
    out
}

/// The Sheaim's wild gates on tiles the human has revealed, as `area_effects` of the kind `wild_gate`:
/// `turns_left` until the next creature for the gate's owner (null for others, and at the limit), and
/// the tooltip's `lines`.
fn wild_gate_marks(v: &Viewer) -> Vec<Json> {
    let g = v.g;
    let name = g.d.text.name(&g.d.keywords[g.d.t::<ffh_data::KeywordType>("KEYWORD_WILD_GATE")].base.description).to_string();
    let mut out = Vec::new();
    for (i, w) in g.wild_gates.iter().enumerate().filter(|(_, w)| v.plot_revealed(w.plot)) {
        let ours = v.h == w.owner;
        let (x, y) = g.map.xy(w.plot);
        let waits = w.units.len() as i32 >= g.wild_gate_limit() || g.wild_gate_exit(i).is_none();
        out.push(crate::jobj! {
            "kind" => "wild_gate", "label" => name.as_str(), "owner" => w.owner, "x" => x, "y" => y, "radius" => 0,
            "turns_left" => (ours && !waits).then(|| g.wild_gate_turns(i)),
            "lines" => if ours { g.wild_gate_calc(i) } else { Vec::new() },
            "plots" => Json::Arr(vec![crate::jarr![x, y]]),
        });
    }
    out
}

/// `delves`: each tunnel end the human has revealed, `{x, y, to: [x, y]}`.
pub fn delves(v: &Viewer) -> Json {
    let g = v.g;
    let mut out = Vec::new();
    for &(a, b) in &g.delves {
        for (here, there) in [(a, b), (b, a)] {
            if v.plot_revealed(here) {
                let (x, y) = g.map.xy(here);
                let (tx, ty) = g.map.xy(there);
                // The other end for people, by the nearest city the human knows of (`to_place`:
                // `Prespur` on its plot, `a plot near Prespur`; null when none is known).
                let known = g.cities.ids().into_iter().filter(|&c| g.map.plot_idx(g.cities[c].x, g.cities[c].y).is_some_and(|q| v.plot_revealed(q)));
                let place = crate::view::nearest_city(g, known, tx, ty).map(|(c, here)| {
                    let name = crate::view::city_name(g, c);
                    if here { name } else { format!("a plot near {name}") }
                });
                out.push(crate::jobj! { "x" => x, "y" => y, "to" => Json::Arr(vec![Json::from(tx), Json::from(ty)]), "to_place" => place });
            }
        }
    }
    Json::Arr(out)
}
