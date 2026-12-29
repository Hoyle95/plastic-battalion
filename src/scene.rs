use kit::math::{Quat, Vec3, vec3};
use sim::{ARMIES, Kind, Make, ONE, Obstacle, ways};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Instance {
    pub position: Vec3,
    pub scale: f32,
    pub rotation: Quat,
    pub tint: Vec3,
    pub kind: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Model {
    Table,
    Book,
    Block,
    Pencil,
    Mug,
}

pub const FIGURES: usize = 106;
pub const FIXER_TOOL: u32 = 98;
pub const FIXER_REACH: u32 = 97;
pub const FIXER_ARM: u32 = 96;
pub const PROP: u32 = 91;
pub const BARRACKS_TOP: u32 = 90;
pub const ANNEX_TOP: u32 = 89;
pub const CAR: u8 = 9;
pub const FIXER: u8 = 10;
pub const COPTER: u8 = 11;
pub const WINDUP: u8 = 12;
pub const RADIO: u8 = 13;
pub const MEDIC: u8 = 14;
pub const RADIO_PARTS: u32 = 69;
pub const MEDIC_PARTS: u32 = 93;
pub const CAR_GUN: u32 = 72;
pub const FLAK_GUN: u32 = 75;
pub const ROTOR: u32 = 76;
pub const TAIL_ROTOR: u32 = 77;
pub const FOOT: u32 = 78;
pub const KEY: u32 = 79;
pub const PLANE: u32 = 80;
pub const CHUTE: u32 = 81;
pub const FLAG: u32 = 39;
pub const HOSE: u32 = 40;
pub const NOZZLE: u32 = 41;
pub const BLOB: u32 = 42;
pub const POOL: u32 = 43;
pub const GOO: u32 = 44;
pub const MIXED: u32 = 45;
pub const GRENADE: u32 = 46;
pub const ROCKET: u32 = 47;
pub const PUFF: u32 = 48;
pub const BOMB: u32 = 49;
pub const BRICK: u32 = 50;
pub const ODDS: u32 = 82;
pub const DINO: u32 = 87;
pub const PAIL: u32 = 88;
pub const ARM: u32 = 57;
pub const TORCH: u32 = 58;
pub const HATCH: u32 = 59;
pub const TOWERS: [u32; 3] = [36, 60, 61];

pub fn mount(who: Kind) -> u32 {
    match who {
        Kind::Gunner => 99,
        Kind::Grenadier => 100,
        Kind::Bazooka => 101,
        Kind::Sniper => 102,
        Kind::Mortar => 103,
        Kind::Radio => 104,
        Kind::Medic => 105,
        _ => 62,
    }
}

pub const VAT: u32 = 63;
pub const PARTS: usize = 23;
pub const TRUCK: u8 = 7;
pub const TURRET: usize = 21;
pub const TRACK: usize = 22;
pub const FIRST_PART: usize = 9;
pub const SHARD: usize = 32;
pub const BUILDING: u32 = 33;
pub const ANNEX: u32 = 5;
pub const ANNEX_TALL: f32 = 18.0;
pub const TOP_TALL: f32 = 11.5;

pub fn crown(make: Make) -> f32 {
    if make == Make::Barracks { 9.4 } else { ANNEX_TALL }
}
const TALL: [f32; 7] = [12.9, 5.3, 7.1, 7.9, 10.9, 5.4, 3.2];

pub fn house(make: Make) -> u32 {
    match make {
        Make::Bunker => 73,
        Make::Flak => 74,
        _ => BUILDING + make as u32,
    }
}

pub fn part(shape: usize) -> u32 {
    match shape {
        0..=PARTS => (FIRST_PART + shape) as u32,
        _ if shape <= PARTS + 3 => RADIO_PARTS + (shape - PARTS - 1) as u32,
        _ => MEDIC_PARTS + (shape - PARTS - 4) as u32,
    }
}

pub fn shape(figure: u32) -> usize {
    match figure {
        MEDIC_PARTS.. => (figure - MEDIC_PARTS) as usize + PARTS + 4,
        RADIO_PARTS.. => (figure - RADIO_PARTS) as usize + PARTS + 1,
        _ => figure as usize - FIRST_PART,
    }
}

pub fn tall(make: Make, level: u8) -> f32 {
    match (make, level) {
        (Make::Tower, 2) => 13.1,
        (Make::Tower, 3..) => 14.6,
        _ => TALL[make as usize],
    }
}

pub const RIM: f32 = 4.75;
pub const VAT_WIDE: f32 = 3.4;

pub fn brim(stock: f32) -> f32 {
    3.0 + 1.2 * (stock / 1500.0).clamp(0.0, 1.0).sqrt()
}

pub const SOLDIERS: usize = 7;
pub const FIRST_FIGURE: usize = 5;
pub const ROOM: usize = FIRST_FIGURE + FIGURES;
pub const MESHES: [&[u8]; 112] = [
    include_bytes!("../assets/meshes/table.mesh"),
    include_bytes!("../assets/meshes/book.mesh"),
    include_bytes!("../assets/meshes/block.mesh"),
    include_bytes!("../assets/meshes/pencil.mesh"),
    include_bytes!("../assets/meshes/mug.mesh"),
    include_bytes!("../assets/meshes/rifleman.mesh"),
    include_bytes!("../assets/meshes/charger.mesh"),
    include_bytes!("../assets/meshes/grenadier.mesh"),
    include_bytes!("../assets/meshes/bazooka.mesh"),
    include_bytes!("../assets/meshes/gunner.mesh"),
    include_bytes!("../assets/meshes/sniper.mesh"),
    include_bytes!("../assets/meshes/mortar.mesh"),
    include_bytes!("../assets/meshes/truck.mesh"),
    include_bytes!("../assets/meshes/tank.mesh"),
    include_bytes!("../assets/meshes/rifleman_legs.mesh"),
    include_bytes!("../assets/meshes/rifleman_chest.mesh"),
    include_bytes!("../assets/meshes/rifleman_head.mesh"),
    include_bytes!("../assets/meshes/charger_legs.mesh"),
    include_bytes!("../assets/meshes/charger_chest.mesh"),
    include_bytes!("../assets/meshes/charger_head.mesh"),
    include_bytes!("../assets/meshes/grenadier_legs.mesh"),
    include_bytes!("../assets/meshes/grenadier_chest.mesh"),
    include_bytes!("../assets/meshes/grenadier_head.mesh"),
    include_bytes!("../assets/meshes/bazooka_legs.mesh"),
    include_bytes!("../assets/meshes/bazooka_chest.mesh"),
    include_bytes!("../assets/meshes/bazooka_head.mesh"),
    include_bytes!("../assets/meshes/gunner_legs.mesh"),
    include_bytes!("../assets/meshes/gunner_chest.mesh"),
    include_bytes!("../assets/meshes/gunner_head.mesh"),
    include_bytes!("../assets/meshes/sniper_legs.mesh"),
    include_bytes!("../assets/meshes/sniper_chest.mesh"),
    include_bytes!("../assets/meshes/sniper_head.mesh"),
    include_bytes!("../assets/meshes/mortar_legs.mesh"),
    include_bytes!("../assets/meshes/mortar_chest.mesh"),
    include_bytes!("../assets/meshes/mortar_head.mesh"),
    include_bytes!("../assets/meshes/turret.mesh"),
    include_bytes!("../assets/meshes/track.mesh"),
    include_bytes!("../assets/meshes/shard.mesh"),
    include_bytes!("../assets/meshes/quarters.mesh"),
    include_bytes!("../assets/meshes/barracks.mesh"),
    include_bytes!("../assets/meshes/depot.mesh"),
    include_bytes!("../assets/meshes/tower.mesh"),
    include_bytes!("../assets/meshes/garage.mesh"),
    include_bytes!("../assets/meshes/annex.mesh"),
    include_bytes!("../assets/meshes/flag.mesh"),
    include_bytes!("../assets/meshes/hose.mesh"),
    include_bytes!("../assets/meshes/nozzle.mesh"),
    include_bytes!("../assets/meshes/blob.mesh"),
    include_bytes!("../assets/meshes/pool.mesh"),
    include_bytes!("../assets/meshes/goo.mesh"),
    include_bytes!("../assets/meshes/goo_mixed.mesh"),
    include_bytes!("../assets/meshes/grenade.mesh"),
    include_bytes!("../assets/meshes/rocket.mesh"),
    include_bytes!("../assets/meshes/puff.mesh"),
    include_bytes!("../assets/meshes/bomb.mesh"),
    include_bytes!("../assets/meshes/brick.mesh"),
    include_bytes!("../assets/meshes/brick_single.mesh"),
    include_bytes!("../assets/meshes/brick_square.mesh"),
    include_bytes!("../assets/meshes/brick_long.mesh"),
    include_bytes!("../assets/meshes/brick_flat.mesh"),
    include_bytes!("../assets/meshes/brick_roof.mesh"),
    include_bytes!("../assets/meshes/brick_round.mesh"),
    include_bytes!("../assets/meshes/arm.mesh"),
    include_bytes!("../assets/meshes/torch.mesh"),
    include_bytes!("../assets/meshes/hatch.mesh"),
    include_bytes!("../assets/meshes/tower_roof.mesh"),
    include_bytes!("../assets/meshes/tower_gun.mesh"),
    include_bytes!("../assets/meshes/mount.mesh"),
    include_bytes!("../assets/meshes/vat.mesh"),
    include_bytes!("../assets/meshes/car.mesh"),
    include_bytes!("../assets/meshes/fixer.mesh"),
    include_bytes!("../assets/meshes/copter.mesh"),
    include_bytes!("../assets/meshes/windup.mesh"),
    include_bytes!("../assets/meshes/radio.mesh"),
    include_bytes!("../assets/meshes/radio_legs.mesh"),
    include_bytes!("../assets/meshes/radio_chest.mesh"),
    include_bytes!("../assets/meshes/radio_head.mesh"),
    include_bytes!("../assets/meshes/car_gun.mesh"),
    include_bytes!("../assets/meshes/bunker.mesh"),
    include_bytes!("../assets/meshes/flak.mesh"),
    include_bytes!("../assets/meshes/flak_gun.mesh"),
    include_bytes!("../assets/meshes/rotor.mesh"),
    include_bytes!("../assets/meshes/tail_rotor.mesh"),
    include_bytes!("../assets/meshes/windup_foot.mesh"),
    include_bytes!("../assets/meshes/windup_key.mesh"),
    include_bytes!("../assets/meshes/plane.mesh"),
    include_bytes!("../assets/meshes/chute.mesh"),
    include_bytes!("../assets/meshes/cap.mesh"),
    include_bytes!("../assets/meshes/peg.mesh"),
    include_bytes!("../assets/meshes/button.mesh"),
    include_bytes!("../assets/meshes/die.mesh"),
    include_bytes!("../assets/meshes/straw.mesh"),
    include_bytes!("../assets/meshes/dino.mesh"),
    include_bytes!("../assets/meshes/bucket.mesh"),
    include_bytes!("../assets/meshes/annex_top.mesh"),
    include_bytes!("../assets/meshes/barracks_top.mesh"),
    include_bytes!("../assets/meshes/prop.mesh"),
    include_bytes!("../assets/meshes/medic.mesh"),
    include_bytes!("../assets/meshes/medic_legs.mesh"),
    include_bytes!("../assets/meshes/medic_chest.mesh"),
    include_bytes!("../assets/meshes/medic_head.mesh"),
    include_bytes!("../assets/meshes/fixer_arm.mesh"),
    include_bytes!("../assets/meshes/fixer_reach.mesh"),
    include_bytes!("../assets/meshes/fixer_tool.mesh"),
    include_bytes!("../assets/meshes/mount_twin.mesh"),
    include_bytes!("../assets/meshes/mount_lobber.mesh"),
    include_bytes!("../assets/meshes/mount_rockets.mesh"),
    include_bytes!("../assets/meshes/mount_rifle.mesh"),
    include_bytes!("../assets/meshes/mount_mortar.mesh"),
    include_bytes!("../assets/meshes/mount_mast.mesh"),
    include_bytes!("../assets/meshes/mount_aid.mesh"),
    include_bytes!("../assets/meshes/room.mesh"),
];

const WHITE: Vec3 = vec3(1.0, 1.0, 1.0);
const RED: Vec3 = vec3(0.42, 0.035, 0.03);
const BLUE: Vec3 = vec3(0.03, 0.13, 0.2);
const YELLOW: Vec3 = vec3(0.55, 0.32, 0.05);
const TEAL: Vec3 = vec3(0.04, 0.24, 0.2);

pub struct Scene {
    pub props: Vec<(Model, Instance)>,
    pub obstacles: Vec<Obstacle>,
    pub heaps: Vec<[i32; 2]>,
    pub prizes: Vec<[i32; 2]>,
    pub home: [i32; 2],
}

fn fixed(v: f32) -> i32 {
    (v * ONE as f32).round() as i32
}

impl Scene {
    fn put(&mut self, model: Model, position: Vec3, turn: f32, tint: Vec3) {
        let rotation = Quat::axis_angle(Vec3::UP, turn);
        self.props.push((model, Instance { position, scale: 1.0, rotation, tint, kind: 0 }));
    }

    fn wall(&mut self, x: f32, z: f32, half_x: f32, half_z: f32, turn: f32) {
        self.obstacles.push(Obstacle::Rect {
            x: fixed(x),
            z: fixed(z),
            half_x: fixed(half_x),
            half_z: fixed(half_z),
            cos: fixed(turn.cos()),
            sin: fixed(turn.sin()),
        });
    }

    fn books(&mut self, x: f32, z: f32, turn: f32, colors: &[Vec3]) {
        for (i, tint) in colors.iter().enumerate() {
            let twist = ((i * 37 % 11) as f32 - 5.0) * 0.035;
            let shift = (i * 53 % 7) as f32 * 0.25 - 0.75;
            self.put(Model::Book, vec3(x + shift, 1.4 + i as f32 * 2.8, z - shift * 0.6), turn + twist, *tint);
        }
        self.wall(x, z, 11.6, 8.8, turn);
    }

    fn blocks(&mut self, x: f32, z: f32, turn: f32, tower: bool) {
        for (side, twist) in [(-1.95, 0.12), (1.95, -0.16)] {
            let (s, c) = turn.sin_cos();
            self.put(Model::Block, vec3(x + c * side, 1.68, z - s * side), turn + twist, WHITE);
        }
        if tower {
            self.put(Model::Block, vec3(x, 5.0, z), turn + 0.3, WHITE);
            let top = self.props.last_mut().unwrap();
            top.1.rotation = Quat::axis_angle(Vec3::UP, turn + 0.3) * Quat::axis_angle(vec3(0.0, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
        }
        self.wall(x, z, 3.9, 2.0, turn);
    }

    fn pencil(&mut self, x: f32, z: f32, turn: f32) {
        self.put(Model::Pencil, vec3(x, 0.37, z), 0.0, WHITE);
        let lying = Quat::axis_angle(vec3(1.0, 0.0, 0.0), 0.52);
        self.props.last_mut().unwrap().1.rotation = Quat::axis_angle(Vec3::UP, turn) * lying;
        self.wall(x, z, 8.5, 0.4, turn);
    }

    fn mug(&mut self, x: f32, z: f32, turn: f32) {
        self.put(Model::Mug, vec3(x, 0.0, z), turn, WHITE);
        self.obstacles.push(Obstacle::Circle { x: fixed(x), z: fixed(z), radius: fixed(4.1) });
        self.obstacles.push(Obstacle::Circle { x: fixed(x + turn.cos() * 5.0), z: fixed(z - turn.sin() * 5.0), radius: fixed(1.6) });
    }

    fn table() -> Scene {
        let mut s = Scene { props: Vec::new(), obstacles: Vec::new(), heaps: Vec::new(), prizes: Vec::new(), home: [0; 2] };
        s.put(Model::Table, vec3(0.0, -2.0, 0.0), 0.0, WHITE);
        s.props[0].1.kind = 1;
        s
    }

    pub fn corners() -> Scene {
        let mut s = Scene::table();
        let half = std::f32::consts::PI;
        for army in 0..ARMIES as u8 {
            let [x, z] = ways(army).map(|v| v as f32);
            let face = |turn: f32| if x * z > 0.0 { turn } else { -turn } + if x > 0.0 { 0.0 } else { half };
            s.books(x * -56.0, z * 32.0, face(0.5), if z > 0.0 { &[RED, YELLOW, TEAL] } else { &[TEAL, BLUE, RED] });
            s.blocks(x * -68.0, z * 86.0, face(1.2), x > 0.0);
            s.mug(x * -118.0, z * 16.0, face(0.7));
            s.pencil(x * -22.0, z * 76.0, face(1.1));
            s.heaps.extend(CORNER.map(|p| [p[0] * x as i32 * ONE, p[1] * z as i32 * ONE]));
        }
        s.blocks(-15.0, 0.0, half * 0.5, false);
        s.blocks(15.0, 0.0, half * 0.5, false);
        s.prizes = PRIZES.map(|p| p.map(|v| v * ONE)).to_vec();
        s.home = [-132 * ONE, 76 * ONE];
        s
    }

    pub fn tabletop() -> Scene {
        let mut s = Scene::table();
        s.blocks(-14.0, -10.0, 0.25, true);
        s.blocks(30.0, 34.0, -0.7, true);
        s.blocks(-62.0, 30.0, 1.1, false);
        s.blocks(84.0, -18.0, 0.5, true);
        s.books(20.0, -26.0, 0.2, &[RED, BLUE, YELLOW]);
        s.books(-78.0, -40.0, -0.5, &[TEAL, RED]);
        s.books(-30.0, 56.0, 0.9, &[YELLOW, TEAL, BLUE, RED]);
        s.books(92.0, 48.0, -0.15, &[BLUE]);
        s.mug(-34.0, -50.0, 0.7);
        s.mug(62.0, -60.0, 2.6);
        s.pencil(4.0, 12.0, 0.42);
        s.pencil(-46.0, 4.0, -0.9);
        s.pencil(58.0, 10.0, 1.3);
        s
    }
}

const CORNER: [[i32; 2]; 4] = [[-152, 42], [-94, 100], [-92, 56], [-36, 48]];
const PRIZES: [[i32; 2]; 2] = [[0, -24], [0, 24]];
