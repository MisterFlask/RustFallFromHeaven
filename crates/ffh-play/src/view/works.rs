//! City works as the human sees them (docs/WORKS.md): the `city` query's `crews` and the view's
//! `work_sites`. A work site is named by what is built there ("Mine on Copper", "Road to
//! Prespur"), never by its coordinates; `x` and `y` are for the client to find the plot.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::view::Viewer;

/// The progress of `build` at `plot` in percent of its build time (0..=100).
fn percent(g: &Game, plot: PlotIdx, build: BuildType) -> i32 {
    let time = g.plot_get_build_time(plot, build);
    if time <= 0 {
        return 100;
    }
    (g.map.plots[plot].build_progress[build] * 100 / time).clamp(0, 100)
}

/// What city `c`'s crews do: `building` (they have a build), `stopped` (work rate 0: disorder),
/// `choosing` (no build; they choose one at the end of the turn), `idle` (nothing to build).
fn state(g: &Game, c: CityId, rate: i32) -> &'static str {
    if g.cities[c].crew_build.is_some() {
        "building"
    } else if rate <= 0 {
        "stopped"
    } else if g.city_choose_crew_build_default(c).is_some() {
        "choosing"
    } else {
        "idle"
    }
}

/// The `city` query's `crews`: `{rate, state, build: {build, x, y, turns, label, name, percent} |
/// null}`.
pub fn crews_json(g: &Game, c: CityId) -> Json {
    let rate = g.city_crew_rate(c);
    crate::jobj! {
        "rate" => rate,
        "state" => state(g, c, rate),
        "build" => match g.cities[c].crew_build {
            Some((q, b)) => {
                let (x, y) = g.map.xy(q);
                crate::jobj! {
                    "build" => Json::idx(b),
                    "x" => x,
                    "y" => y,
                    "turns" => g.city_crew_turns_left(c, q, b).map_or(Json::Null, Json::from),
                    "label" => crate::names::resolve_keys(g.d, &g.crew_build_label(c, q, b)).into_owned(),
                    "name" => g.crew_build_name(b),
                    "percent" => percent(g, q, b),
                }
            }
            None => Json::Null,
        },
    }
}

/// The view's `work_sites`: for each city of the followed player whose crews have a build,
/// `{city, city_name, x, y, build, name, label, turns, percent}` (`turns` null at work rate 0).
pub fn work_sites(v: &Viewer) -> Json {
    let g = v.g;
    let out = g.players[v.h].cities.iter().copied().filter(|&c| g.cities.contains(c)).filter_map(|c| {
        let (q, b) = g.cities[c].crew_build?;
        let (x, y) = g.map.xy(q);
        Some(crate::jobj! {
            "city" => c,
            "city_name" => crate::view::city_name(g, c),
            "x" => x,
            "y" => y,
            "build" => Json::idx(b),
            "name" => g.crew_build_name(b),
            "label" => crate::names::resolve_keys(g.d, &g.crew_build_label(c, q, b)).into_owned(),
            "turns" => g.city_crew_turns_left(c, q, b).map_or(Json::Null, Json::from),
            "percent" => percent(g, q, b),
        })
    });
    Json::Arr(out.collect())
}
