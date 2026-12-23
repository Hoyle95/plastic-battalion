use crate::{Kind, ONE};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Soldier,
    Vehicle,
    Building,
}

pub(crate) struct Arms {
    pub range: i64,
    pub least: i64,
    pub reload: [u8; 2],
    pub harm: [i32; 2],
    pub odds: i64,
    pub good: [i32; 3],
    pub steady: bool,
    pub blast: Option<Blast>,
}

pub(crate) struct Blast {
    pub reach: i64,
    pub edge: i32,
    pub wreck: i32,
    pub flight: [i64; 2],
    pub stray: i64,
}

const CM: i64 = ONE as i64;

pub(crate) fn mounted() -> Arms {
    Arms { range: 38 * CM, least: 0, reload: [2, 2], harm: [26, 14], odds: 84, good: [100, 25, 30], steady: false, blast: None }
}

impl Kind {
    pub fn class(self) -> Class {
        match self {
            Kind::Truck | Kind::Tank => Class::Vehicle,
            _ => Class::Soldier,
        }
    }

    pub(crate) fn arms(self) -> Arms {
        let blast = |reach: i64, edge, wreck, flight, stray| Some(Blast { reach: reach * CM / 2, edge, wreck, flight, stray });
        let rifle = Arms { range: 32 * CM, least: 0, reload: [26, 18], harm: [25, 26], odds: 72, good: [100, 40, 100], steady: false, blast: None };
        match self {
            Kind::Soldier | Kind::Truck => rifle,
            Kind::Gunner => Arms { range: 34 * CM, reload: [5, 2], harm: [23, 13], odds: 80, good: [100, 25, 40], steady: true, ..rifle },
            Kind::Sniper => Arms { range: 58 * CM, reload: [74, 16], harm: [160, 40], odds: 130, good: [100, 0, 0], steady: true, ..rifle },
            Kind::Grenadier => Arms { range: 24 * CM, reload: [74, 24], harm: [115, 0], good: [100, 45, 100], blast: blast(12, 25, 140, [9, 3000], 9), ..rifle },
            Kind::Bazooka => Arms { range: 38 * CM, reload: [100, 24], harm: [150, 0], good: [40, 230, 100], blast: blast(8, 60, 420, [2, 4 * CM], 16), ..rifle },
            Kind::Mortar => Arms { range: 66 * CM, least: 14 * CM, reload: [120, 30], harm: [130, 0], good: [70, 50, 100], steady: true, blast: blast(14, 25, 520, [26, 3 * CM], 14), ..rifle },
            Kind::Tank => Arms { range: 42 * CM, reload: [64, 16], harm: [150, 0], good: [70, 100, 100], blast: blast(6, 40, 460, [1, 7 * CM], 18), ..rifle },
        }
    }
}
