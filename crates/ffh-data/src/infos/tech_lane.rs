//! This game's own info class for the tech tree's lanes (not FFH2's): `tech_lanes.jsonc`. A lane
//! groups techs for the tech tree's layout only (a band of the tree, named); it has no rule.

use super::InfoBase;
use crate::define_idx;
use crate::enums::*;
use crate::idx::IdxVec;
use crate::registry::Rd;

define_idx!(/// A lane of the tech tree (`TECHLANE_*`, tech_lanes.jsonc).
TechLaneType);

/// One lane of the tech tree (this game's `TechLaneInfo`).
#[derive(Debug, Clone, Default)]
pub struct TechLaneInfo {
    pub base: InfoBase,
    /// The techs drawn in the lane. A tech may be listed in several lanes: it goes to the one it
    /// is a capstone of, else the first.
    pub techs: Vec<TechType>,
    /// The tech each alignment adds to the lane (the Faith lane: Righteousness for the good,
    /// Commune with Nature for the neutral, Malevolent Designs for the evil), for the viewer's
    /// alignment of the moment.
    pub alignment_techs: IdxVec<AlignmentType, Option<TechType>>,
    /// The lane's late techs: placed in this lane first.
    pub capstones: Vec<TechType>,
}

pub fn read_tech_lane(rd: &Rd) -> TechLaneInfo {
    TechLaneInfo {
        base: InfoBase::read(rd),
        techs: rd.ref_list("techs"),
        alignment_techs: rd.pairs_ref("alignment_techs"),
        capstones: rd.ref_list("capstones"),
    }
}
