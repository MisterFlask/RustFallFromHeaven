//! A career has a primary and a secondary. A Chaos mutation is a permanent grant, never a pick.
use crate::{PromotionType, Rd};
pub use ffh_battle::training::{Archetype, Mutation};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Training {
    Primary(Archetype),
    /// A primary of one unit type, which starts with it and never chooses. It fights by the
    /// archetype's battle rule.
    Role(Archetype),
    Sphere(Archetype, PromotionType),
    SecondSphere(Archetype, PromotionType),
    Specialty(Specialty),
    Mutation(Mutation),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Specialty {
    Class,
    CityAssault,
    Woods,
    Hills,
    Desert,
    Winter,
    VeteranHunter,
    Bully,
    HeroSlayer,
    Banishment,
}

impl Training {
    pub fn primary(self) -> Option<Archetype> {
        match self {
            Self::Primary(a) | Self::Role(a) | Self::Sphere(a, _) => Some(a),
            _ => None,
        }
    }

    pub fn sphere(self) -> Option<PromotionType> {
        match self {
            Self::Sphere(_, p) | Self::SecondSphere(_, p) => Some(p),
            _ => None,
        }
    }

    pub(crate) fn read(rd: &Rd) -> Option<Self> {
        let key = rd.child("training")?;
        let kind = key.text();
        if let Some(a) = Archetype::parse(kind) {
            return Some(match rd.rf::<PromotionType>("sphere") {
                Some(p) if rd.bool("secondary") => Self::SecondSphere(a, p),
                Some(p) => Self::Sphere(a, p),
                None if rd.bool("role") => Self::Role(a),
                None => Self::Primary(a),
            });
        }
        if let Some(m) = Mutation::parse(kind) {
            return Some(Self::Mutation(m));
        }
        use Specialty::*;
        Some(Self::Specialty(match kind {
            "CLASS" => Class,
            "CITY_ASSAULT" => CityAssault,
            "WOODS" => Woods,
            "HILLS" => Hills,
            "DESERT" => Desert,
            "WINTER" => Winter,
            "VETERAN_HUNTER" => VeteranHunter,
            "BULLY" => Bully,
            "HERO_SLAYER" => HeroSlayer,
            "BANISHMENT" => Banishment,
            _ => {
                rd.cx.warn(format!("Unknown training '{kind}'"));
                return None;
            }
        }))
    }
}
