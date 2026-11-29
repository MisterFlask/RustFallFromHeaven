//! Map scripts: the replacement for the Python map script module that the DLL consults
//! through `gDLL->getPythonIFace()->getMapScriptModule()` (Civ4 map scripts are Python and not
//! part of FFH2's rules; this port ships its own, implementing [`MapScript`]).
//!
//! Every hook mirrors one `callFunction(getMapScriptModule(), "<name>", ...)` site. A hook
//! returning `None` / `false` means "use the DLL default" (C++ `pythonUsingDefaultImpl()`), so
//! the ported C++ falls through to its own implementation exactly as with a script that does
//! not override the function. [`DefaultMapScript`] overrides nothing.
//!
//! Call sites clone the `Arc` first (`let ms = self.map_script.clone(); ms.hook(self, ..)`).


use std::sync::Arc;

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

pub trait MapScript: Send + Sync {
    /// Script name (C++ `gDLL->getMapScriptName()`).
    fn name(&self) -> &str {
        "default"
    }

    // ---- CvMap::init / CvMap::reset ----

    /// `beforeInit` (CvMap::init, before the map is reset).
    fn before_init(&self, _g: &mut Game) {}

    /// `getGridSize(worldSize)`: map size in cells (C++ multiplies by the landscape's plots per
    /// cell). `None` = `CvWorldInfo` grid size.
    fn get_grid_size(&self, _g: &Game, _world_size: WorldSizeType) -> Option<(i32, i32)> {
        None
    }

    /// `getTopLatitude`.
    fn get_top_latitude(&self, _g: &Game) -> Option<i32> {
        None
    }

    /// `getBottomLatitude`.
    fn get_bottom_latitude(&self, _g: &Game) -> Option<i32> {
        None
    }

    /// `getWrapX`.
    fn get_wrap_x(&self, _g: &Game) -> Option<bool> {
        None
    }

    /// `getWrapY`.
    fn get_wrap_y(&self, _g: &Game) -> Option<bool> {
        None
    }

    // ---- CvMapGenerator ----

    /// `beforeGeneration` (no default behaviour).
    fn before_generation(&self, _g: &mut Game) {}

    /// `generateRandomMap`: true = handled by the script (skips plot types and terrain).
    fn generate_random_map(&self, _g: &mut Game) -> bool {
        false
    }

    /// `generatePlotTypes`: one plot type per plot index. `None` = all `PLOT_LAND` (C++ default).
    fn generate_plot_types(&self, _g: &mut Game) -> Option<Vec<PlotType>> {
        None
    }

    /// `generateTerrainTypes`: one terrain per plot index. `None` = keep the terrain set by
    /// `setPlotTypes` (C++ default).
    fn generate_terrain_types(&self, _g: &mut Game) -> Option<Vec<TerrainType>> {
        None
    }

    /// `addRivers`: true = handled by the script.
    fn add_rivers(&self, _g: &mut Game) -> bool {
        false
    }

    /// `addLakes`: true = handled by the script.
    fn add_lakes(&self, _g: &mut Game) -> bool {
        false
    }

    /// `addFeatures`: true = handled by the script.
    fn add_features(&self, _g: &mut Game) -> bool {
        false
    }

    /// `addBonuses`: true = handled by the script.
    fn add_bonuses(&self, _g: &mut Game) -> bool {
        false
    }

    /// `addBonusType(eBonus)`: true = handled by the script.
    fn add_bonus_type(&self, _g: &mut Game, _bonus: BonusType) -> bool {
        false
    }

    /// `addGoodies`: true = handled by the script. C++ quirk: FfH's `addImprovements` and
    /// `addUniqueImprovements` also consult `addGoodies` (so the hook runs up to three times).
    fn add_goodies(&self, _g: &mut Game) -> bool {
        false
    }

    /// `afterGeneration` (no default behaviour).
    fn after_generation(&self, _g: &mut Game) {}

    /// Final generation-only resource policy, after starting-plot normalization, far shores
    /// and mana typing, before free units. Default maps preserve the standard placement.
    fn after_starting_resources(&self, _g: &mut Game) {}

    /// The plots the script would rather have this unique improvement on
    /// (`Game::mapgen_add_unique_improvements`). `None` = any valid plot (the DLL rule). With
    /// `Some(plots)`, only those are candidates; when none of them is valid, every plot is a
    /// candidate again, so a feature is never lost to the preference.
    fn unique_improvement_plots(&self, _g: &Game, _improvement: ImprovementType) -> Option<Vec<PlotIdx>> {
        None
    }

    /// This game's named seas (docs/NAVAL.md, 4.1): true = the script cut them itself (with
    /// `Game::map_cut_seas_named`). Called by `Game::map_generate_seas` after the old seas are
    /// cleared.
    fn generate_seas(&self, _g: &mut Game) -> bool {
        false
    }

    /// `canPlaceBonusAt(plot)`: `None` = DLL rules.
    fn can_place_bonus_at(&self, _g: &Game, _plot: PlotIdx) -> Option<bool> {
        None
    }

    /// `canPlaceGoodyAt(plot)`: `None` = DLL rules.
    fn can_place_goody_at(&self, _g: &Game, _plot: PlotIdx) -> Option<bool> {
        None
    }

    /// `getRiverStartCardinalDirection(plot)`: `None` = lowest river altitude.
    fn get_river_start_cardinal_direction(&self, _g: &Game, _plot: PlotIdx) -> Option<CardinalDirectionType> {
        None
    }

    /// `getRiverAltitude(plot)`: `None` = DLL formula.
    fn get_river_altitude(&self, _g: &Game, _plot: PlotIdx) -> Option<i32> {
        None
    }

    // ---- CvGame ----

    /// `assignStartingPlots`: true = handled by the script (after the DLL's preset-plot pass).
    fn assign_starting_plots(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeStartingPlotLocations`: true = handled by the script.
    fn normalize_starting_plot_locations(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeAddRiver`: true = handled by the script.
    fn normalize_add_river(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeRemovePeaks`: true = handled by the script.
    fn normalize_remove_peaks(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeAddLakes`: true = handled by the script.
    fn normalize_add_lakes(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeRemoveBadFeatures`: true = handled by the script.
    fn normalize_remove_bad_features(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeRemoveBadTerrain`: true = handled by the script.
    fn normalize_remove_bad_terrain(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeAddFoodBonuses`: true = handled by the script.
    fn normalize_add_food_bonuses(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeAddGoodTerrain`: true = handled by the script.
    fn normalize_add_good_terrain(&self, _g: &mut Game) -> bool {
        false
    }

    /// `normalizeAddExtras`: true = handled by the script.
    fn normalize_add_extras(&self, _g: &mut Game) -> bool {
        false
    }

    /// `isBonusIgnoreLatitude`: `None` = false.
    fn is_bonus_ignore_latitude(&self, _g: &Game) -> Option<bool> {
        None
    }

    // ---- CvPlayer ----

    /// `findStartingArea(ePlayer)`: an area id or -1 (no preference). `None` = DLL search.
    fn find_starting_area(&self, _g: &Game, _p: PlayerId) -> Option<i32> {
        None
    }

    /// `findStartingPlot(ePlayer)`: `None` = DLL search.
    fn find_starting_plot(&self, _g: &Game, _p: PlayerId) -> Option<PlotIdx> {
        None
    }

    /// `minStartingDistanceModifier`: `None` = 0.
    fn min_starting_distance_modifier(&self, _g: &Game) -> Option<i32> {
        None
    }

    /// `startHumansOnSameTile`: `None` = false.
    fn start_humans_on_same_tile(&self, _g: &Game) -> Option<bool> {
        None
    }
}

/// A map script that overrides nothing (every hook uses the DLL default).
#[derive(Default)]
pub struct DefaultMapScript;

impl MapScript for DefaultMapScript {}

pub type MapScriptRef = Arc<dyn MapScript>;

pub fn default_map_script() -> MapScriptRef {
    Arc::new(DefaultMapScript)
}
