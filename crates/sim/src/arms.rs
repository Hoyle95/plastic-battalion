use crate::{Kind, ONE};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Soldier,
    Vehicle,
    Building,
    Air,
}

pub(crate) struct Arms {
    pub range: i64,
    pub least: i64,
    pub reload: [u8; 2],
    pub harm: [i32; 2],
    pub odds: i64,
    pub good: [i32; 4],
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

pub(crate) fn posted(kind: Kind, top: bool) -> Arms {
    let own = kind.arms();
    let gun = Arms { range: 38 * CM, least: 0, reload: [2, 2], harm: [26, 14], odds: 84, good: [100, 25, 30, 45], blast: None };
    let arms = match (kind, top) {
        (Kind::Soldier, false) => Arms { reload: [19, 13], ..own },
        (Kind::Soldier | Kind::Medic, true) => gun,
        (Kind::Gunner, false) => Arms { range: own.range + 4 * CM, ..own },
        (Kind::Gunner, true) => Arms { range: 42 * CM, harm: [27, 14], good: [100, 40, 35, 90], ..gun },
        (Kind::Grenadier, false) => Arms { range: own.range + 6 * CM, ..own },
        (Kind::Grenadier, true) => Arms { range: 34 * CM, reload: [44, 14], ..own },
        (Kind::Bazooka, false) => Arms { reload: [80, 20], ..own },
        (Kind::Bazooka, true) => Arms { range: 46 * CM, reload: [38, 10], ..own },
        (Kind::Sniper, false) => Arms { reload: [62, 14], ..own },
        (Kind::Sniper, true) => Arms { range: 66 * CM, reload: [40, 10], good: [100, 70, 0, 30], ..own },
        (Kind::Radio, true) => Arms { harm: [15, 9], ..gun },
        (Kind::Mortar, false) => Arms { least: 6 * CM, ..own },
        (Kind::Mortar, true) => Arms { range: 78 * CM, least: 6 * CM, reload: [64, 16], ..own },
        _ => own,
    };
    Arms { range: arms.range + crate::tower::HIGH, odds: arms.odds + 12, ..arms }
}

impl Kind {
    pub fn class(self) -> Class {
        match self {
            Kind::Truck | Kind::Tank | Kind::Car | Kind::Fixer => Class::Vehicle,
            Kind::Copter => Class::Air,
            _ => Class::Soldier,
        }
    }

    pub fn armed(self) -> bool {
        !matches!(self, Kind::Truck | Kind::Fixer | Kind::Medic)
    }

    pub(crate) fn roams(self) -> bool {
        matches!(self, Kind::Car | Kind::Copter)
    }

    pub(crate) fn turret(self) -> bool {
        matches!(self, Kind::Tank | Kind::Car)
    }

    pub(crate) fn arms(self) -> Arms {
        let blast = |reach: i64, edge, wreck, flight, stray| Some(Blast { reach: reach * CM / 2, edge, wreck, flight, stray });
        let rifle = Arms { range: 32 * CM, least: 0, reload: [26, 18], harm: [27, 27], odds: 76, good: [100, 40, 100, 17], blast: None };
        match self {
            Kind::Soldier | Kind::Truck | Kind::Fixer | Kind::Medic => rifle,
            Kind::Radio => Arms { reload: [30, 20], ..rifle },
            Kind::Gunner => Arms { range: 34 * CM, reload: [5, 2], harm: [23, 12], odds: 78, good: [100, 25, 40, 45], ..rifle },
            Kind::Sniper => Arms { range: 58 * CM, reload: [100, 20], harm: [160, 40], odds: 130, good: [100, 0, 0, 0], ..rifle },
            Kind::Car => Arms { range: 34 * CM, reload: [5, 2], harm: [26, 14], odds: 78, good: [100, 40, 35, 30], ..rifle },
            Kind::Copter => Arms { range: 36 * CM, reload: [6, 3], harm: [26, 14], odds: 82, good: [100, 90, 60, 60], ..rifle },
            Kind::Grenadier => Arms { range: 26 * CM, reload: [60, 24], harm: [130, 0], good: [100, 45, 100, 0], blast: blast(13, 25, 140, [9, 3000], 9), ..rifle },
            Kind::Bazooka => Arms { range: 38 * CM, reload: [100, 24], harm: [150, 0], good: [22, 280, 100, 130], blast: blast(8, 60, 420, [2, 4 * CM], 16), ..rifle },
            Kind::Mortar => Arms { range: 66 * CM, least: 14 * CM, reload: [120, 30], harm: [130, 0], good: [50, 50, 100, 0], blast: blast(14, 25, 660, [26, 3 * CM], 14), ..rifle },
            Kind::Tank => Arms { range: 42 * CM, reload: [64, 16], harm: [150, 0], good: [70, 100, 100, 0], blast: blast(6, 40, 640, [1, 7 * CM], 18), ..rifle },
            Kind::Windup => Arms { range: 30 * CM, harm: [420, 0], good: [100, 130, 100, 0], blast: blast(26, 60, 3000, [1, CM], 100), ..rifle },
        }
    }
}
