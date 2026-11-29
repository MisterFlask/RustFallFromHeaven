//! `ffh map-probe`: structure measures of a generated map as one JSON line (docs/MAPGEN.md,
//! "Measures"): for each civilization its land neighbours, the plots that part it from the
//! nearest one, its own land and its reach by sea; the named seas and the far shores, and per
//! far shore how many civilizations' home coasts reach it within 8 and 16 steps by sea.
use ffh_core::game::Game;
use ffh_core::ids::*;
use std::collections::VecDeque;

fn nb(g: &Game, p: PlotIdx) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(p);
    let mut v = Vec::with_capacity(8);
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            if let Some(q) = g.map.plot_xy(x + dx, y + dy) {
                if q != p && !v.contains(&q) {
                    v.push(q);
                }
            }
        }
    }
    v
}

/// BFS steps from the sources (which start at `first`), over plots `pass` allows. -1: not reached.
fn bfs(g: &Game, sources: &[PlotIdx], first: i32, pass: &dyn Fn(PlotIdx) -> bool) -> Vec<i32> {
    let mut d = vec![-1; g.map.plots.len()];
    let mut q = VecDeque::new();
    for &s in sources {
        if d[s.0 as usize] < 0 {
            d[s.0 as usize] = first;
            q.push_back(s);
        }
    }
    while let Some(p) = q.pop_front() {
        for n in nb(g, p) {
            if d[n.0 as usize] < 0 && pass(n) {
                d[n.0 as usize] = d[p.0 as usize] + 1;
                q.push_back(n);
            }
        }
    }
    d
}

/// The fewest land plots that must be closed to part `a` from `b` over land, the plots within 2
/// steps of either left out (they cannot be closed). Capped at `cap`.
fn min_cut(g: &Game, a: PlotIdx, b: PlotIdx, land: &dyn Fn(PlotIdx) -> bool, cap: i32) -> i32 {
    const BIG: i32 = 1 << 20;
    let n = g.map.plots.len();
    let mut head: Vec<Vec<u32>> = vec![Vec::new(); 2 * n];
    let mut to: Vec<u32> = Vec::new();
    let mut cp: Vec<i32> = Vec::new();
    let mut add = |head: &mut Vec<Vec<u32>>, u: usize, v: usize, c: i32| {
        head[u].push(to.len() as u32);
        to.push(v as u32);
        cp.push(c);
        head[v].push(to.len() as u32);
        to.push(u as u32);
        cp.push(0);
    };
    let (ax, ay) = g.map.xy(a);
    let (bx, by) = g.map.xy(b);
    for p in g.map.plot_ids() {
        if !land(p) && p != a && p != b {
            continue;
        }
        let i = p.0 as usize;
        let (x, y) = g.map.xy(p);
        let near = g.step_distance(x, y, ax, ay) <= 2 || g.step_distance(x, y, bx, by) <= 2;
        add(&mut head, 2 * i, 2 * i + 1, if near { BIG } else { 1 });
        for q in nb(g, p) {
            if land(q) || q == a || q == b {
                add(&mut head, 2 * i + 1, 2 * q.0 as usize, BIG);
            }
        }
    }
    let (s, t) = (2 * a.0 as usize, 2 * b.0 as usize + 1);
    let mut flow = 0;
    while flow < cap {
        let mut prev: Vec<i32> = vec![-1; 2 * n];
        let mut seen = vec![false; 2 * n];
        seen[s] = true;
        let mut q = VecDeque::new();
        q.push_back(s);
        while let Some(u) = q.pop_front() {
            if u == t {
                break;
            }
            for &e in &head[u] {
                let v = to[e as usize] as usize;
                if cp[e as usize] > 0 && !seen[v] {
                    seen[v] = true;
                    prev[v] = e as i32;
                    q.push_back(v);
                }
            }
        }
        if !seen[t] {
            break;
        }
        let mut v = t;
        while v != s {
            let e = prev[v] as usize;
            cp[e] -= 1;
            cp[e ^ 1] += 1;
            v = to[e ^ 1] as usize;
        }
        flow += 1;
    }
    flow
}

pub fn map_probe_json(g: &Game) -> String {
    let np = g.map.plots.len();
    let land = |p: PlotIdx| !g.plot_is_water(p) && !g.plot_is_impassable(p);
    let water = |p: PlotIdx| g.plot_is_water(p) && !g.plot_is_impassable(p);
    let civs: Vec<PlayerId> = g.civ_player_ids().filter(|&p| g.player_get_starting_plot(p).is_some()).collect();
    let starts: Vec<PlotIdx> = civs.iter().map(|&p| g.player_get_starting_plot(p).unwrap()).collect();
    let n = civs.len();
    let ld: Vec<Vec<i32>> = starts.iter().map(|&s| bfs(g, &[s], 0, &land)).collect();
    // Land cells: each passable land plot to the start nearest over land.
    let mut cell = vec![usize::MAX; np];
    for p in g.map.plot_ids() {
        if !land(p) {
            continue;
        }
        let mut best = (i32::MAX, usize::MAX);
        for i in 0..n {
            let d = ld[i][p.0 as usize];
            if d >= 0 && d < best.0 {
                best = (d, i);
            }
        }
        cell[p.0 as usize] = best.1;
    }
    // Far shores: land areas with no start and at least 8 plots.
    let far_area = |p: PlotIdx| {
        g.map.plots[p].area.map(|a| {
            let ar = &g.map.areas[a];
            !ar.water && ar.num_starting_plots == 0 && ar.num_tiles >= 8
        }) == Some(true)
    };
    let big_water = |p: PlotIdx| water(p) && g.map.plots[p].area.map(|a| g.map.areas[a].num_tiles >= 20) == Some(true);
    // Home coast of each civ: big water next to its cell's land within 8 land steps of its start.
    let mut coast: Vec<Vec<PlotIdx>> = vec![Vec::new(); n];
    for p in g.map.plot_ids() {
        let i = cell[p.0 as usize];
        if i == usize::MAX || ld[i][p.0 as usize] > 8 {
            continue;
        }
        for q in nb(g, p) {
            if big_water(q) && !coast[i].contains(&q) {
                coast[i].push(q);
            }
        }
    }
    let far_coast: Vec<PlotIdx> = g.map.plot_ids().filter(|&p| big_water(p) && nb(g, p).into_iter().any(|q| far_area(q))).collect();
    // Each far shore (in `far` order) and its shore water: the big water next to it.
    let far_ids: Vec<AreaId> =
        g.map.areas.iter().filter(|(_, a)| !a.water && a.num_starting_plots == 0 && a.num_tiles >= 8).map(|(id, _)| id).collect();
    let far_shore: Vec<Vec<PlotIdx>> = far_ids
        .iter()
        .map(|&a| g.map.plot_ids().filter(|&p| big_water(p) && nb(g, p).into_iter().any(|q| g.map.plots[q].area == Some(a))).collect())
        .collect();
    // Per far shore: civs whose home coast reaches it within 8 and within 16 steps by sea.
    let mut far_reach = vec![(0u32, 0u32); far_ids.len()];
    let mut out = Vec::new();
    let mut sea_users: Vec<Vec<usize>> = vec![Vec::new(); g.map.seas.len()];
    for i in 0..n {
        let si = starts[i];
        let area = g.map.plots[si].area.unwrap();
        let on_area = g.map.areas[area].num_starting_plots;
        let mut near: Vec<(i32, usize)> = (0..n).filter(|&j| j != i).filter_map(|j| Some(ld[i][starts[j].0 as usize]).filter(|&d| d >= 0).map(|d| (d, j))).collect();
        near.sort();
        let nn = near.first().copied();
        let cut = nn.map(|(_, j)| min_cut(g, si, starts[j], &land, 16)).unwrap_or(-1);
        let within = |k: i32| near.iter().filter(|(d, _)| *d <= k).count();
        let cell_land = (0..np).filter(|&q| cell[q] == i).count();
        let room = (0..np).filter(|&q| cell[q] == i && ld[i][q] <= 10).count();
        let wd = bfs(g, &coast[i], 1, &water);
        let sea_min = |ps: &[PlotIdx]| ps.iter().map(|q| wd[q.0 as usize]).filter(|&d| d > 0).min().unwrap_or(-1);
        let sea_rival = (0..n).filter(|&j| j != i).map(|j| sea_min(&coast[j])).filter(|&d| d > 0).min().unwrap_or(-1);
        let sea_far = sea_min(&far_coast);
        for (k, shore) in far_shore.iter().enumerate() {
            let r = sea_min(shore);
            if r > 0 && r <= 8 {
                far_reach[k].0 += 1;
            }
            if r > 0 && r <= 16 {
                far_reach[k].1 += 1;
            }
        }
        for q in &coast[i] {
            if let Some(s) = g.map.plots[*q].sea {
                if !sea_users[s.0 as usize].contains(&i) {
                    sea_users[s.0 as usize].push(i);
                }
            }
        }
        let (sx, sy) = g.map.xy(si);
        let found = g.player_ai_found_value(civs[i], sx, sy, -1, true, &[]);
        // As a city site (no start-distance terms): what the AI thinks of settling here.
        let site = g.player_ai_found_value(civs[i], sx, sy, -1, false, &[]);
        let coastal = g.plot_is_coastal_land(si, g.d.defines.min_water_size_for_ocean);
        let hills = g.plot_is_hills(si);
        let river = g.plot_is_river(si);
        out.push(format!(
            "{{\"civ\":\"{}\",\"x\":{sx},\"y\":{sy},\"on_area\":{on_area},\"area_plots\":{},\"nn_land\":{},\"n16\":{},\"n24\":{},\"cut\":{cut},\"cell\":{cell_land},\"room10\":{room},\"coast\":{},\"sea_rival\":{sea_rival},\"sea_far\":{sea_far},\"found\":{found},\"site\":{site},\"river\":{river},\"coastal\":{coastal},\"hills\":{hills}}}",
            g.player_get_civilization_type(civs[i]).map(|c| g.d.type_name(c).trim_start_matches("CIVILIZATION_").to_string()).unwrap_or_default(),
            g.map.areas[area].num_tiles,
            nn.map(|x| x.0).unwrap_or(-1),
            within(16),
            within(24),
            coast[i].len(),
        ));
    }
    let seas: Vec<String> = g.map.seas.iter().enumerate().map(|(s, sea)| format!("[{},{}]", sea.plots.len(), sea_users[s].len())).collect();
    let far: Vec<String> = far_ids.iter().map(|&a| g.map.areas[a].num_tiles.to_string()).collect();
    let far_reach: Vec<String> = far_reach.iter().map(|(a, b)| format!("[{a},{b}]")).collect();
    // Water by its distance from any land area of 8+ plots (the most any port could reach), and
    // from the civs' home coasts.
    let shore: Vec<PlotIdx> = g.map.plot_ids().filter(|&p| water(p) && nb(g, p).into_iter().any(|q| !g.plot_is_water(q) && g.map.plots[q].area.map(|a| g.map.areas[a].num_tiles >= 8) == Some(true))).collect();
    let sd = bfs(g, &shore, 1, &water);
    let all_coast: Vec<PlotIdx> = coast.iter().flatten().copied().collect();
    let hd = bfs(g, &all_coast, 1, &water);
    let wn = g.map.plot_ids().filter(|&p| water(p)).count();
    let cnt = |d: &Vec<i32>, k: i32| g.map.plot_ids().filter(|&p| water(p) && (d[p.0 as usize] < 0 || d[p.0 as usize] > k)).count();
    let (w8, w16, h8, h16) = (cnt(&sd, 8), cnt(&sd, 16), cnt(&hd, 8), cnt(&hd, 16));
    let land_n = g.map.plot_ids().filter(|&p| !g.plot_is_water(p)).count();
    let peaks = g.map.plot_ids().filter(|&p| g.plot_is_peak(p)).count();
    format!(
        "{{\"w\":{},\"h\":{},\"land\":{land_n},\"peaks\":{peaks},\"water\":{wn},\"w_gt8\":{w8},\"w_gt16\":{w16},\"h_gt8\":{h8},\"h_gt16\":{h16},\"civs\":[{}],\"seas\":[{}],\"far\":[{}],\"far_reach\":[{}]}}",
        g.map.grid_width,
        g.map.grid_height,
        out.join(","),
        seas.join(","),
        far.join(","),
        far_reach.join(",")
    )
}
