//! Server-ticked boats, rideable carts, cargo carts and coal-fired push carts.
use crate::{
    Block, World,
    machines::{Cell, Machines, PressureBody},
};
use serde::{Deserialize, Serialize};
mod activator;
mod explosives;
pub use explosives::CartBurst;
mod boat;
mod cargo;
mod contact;
mod track;
pub use boat::{boat_position, boat_surface};
pub use track::RailPath;
type Point = [f32; 3];
const CARDINAL: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
pub const CART_HALF_WIDTH: f32 = 0.49;

/// Cells with positive overlap along one axis. Add the original f32 offsets
/// in wider precision so a small overlap cannot round back onto a cell face.
/// An exact touch at the upper endpoint still excludes the next cell.
#[inline]
pub fn occupied_cells(origin: f32, offsets: std::ops::Range<f32>) -> std::ops::Range<i32> {
    let origin = f64::from(origin);
    let low = origin + f64::from(offsets.start);
    let high = origin + f64::from(offsets.end);
    low.floor() as i32..high.ceil() as i32
}

pub fn rail(b: Block) -> bool {
    matches!(b.launch_id(), 27 | 28 | 66 | 211)
}
/// A quarter circle between an ordinary rail's two perpendicular neighbors.
#[derive(Clone, Copy)]
pub struct RailBend {
    x: f32,
    z: f32,
}

impl RailBend {
    pub fn from_neighbors([east, west, south, north]: [bool; 4]) -> Option<Self> {
        (east != west && south != north).then_some(Self {
            x: if east { 1. } else { -1. },
            z: if south { 1. } else { -1. },
        })
    }
    pub fn point(self, angle: f32, radius: f32) -> [f32; 2] {
        [
            0.5 + self.x * (0.5 - radius * angle.cos()),
            0.5 + self.z * (0.5 - radius * angle.sin()),
        ]
    }
    fn advance(self, v: &mut Vehicle, [x, y, z]: Cell, w: &mut World, path: RailPath) {
        use std::f32::consts::FRAC_PI_2;
        let dx = 0.5 - self.x * (v.view.at[0] - x as f32 - 0.5);
        let dz = 0.5 - self.z * (v.view.at[2] - z as f32 - 0.5);
        let angle = dz.atan2(dx).clamp(0., FRAC_PI_2);
        let tangent = [self.x * angle.sin(), -self.z * angle.cos()];
        let sign = if tangent[0] * v.dir[0] + tangent[1] * v.dir[1] >= 0. {
            1.
        } else {
            -1.
        };
        let mut next = angle + sign * v.rail_travel(w.get(x, y, z).is_waterlogged()) * 2.;
        // A saved bend survives the loss of its exit rail. If the player
        // builds a wall there, stop on the arc when the leading face meets it.
        let exit = if sign > 0. {
            usize::from(self.x < 0.)
        } else {
            2 + usize::from(self.z < 0.)
        };
        if path.links[exit].is_none() {
            let [dx, dz] = CARDINAL[exit];
            if w.get(x + dx, y, z + dz).is_solid() {
                let clearance = (2. * CART_HALF_WIDTH).acos();
                let limit = if sign > 0. {
                    clearance
                } else {
                    FRAC_PI_2 - clearance
                };
                if (next - limit) * sign >= 0. {
                    next = limit;
                    v.hit_wall();
                }
            }
        }
        let end = next.clamp(0., FRAC_PI_2);
        let [px, pz] = self.point(end, 0.5);
        v.dir = if next >= FRAC_PI_2 {
            [self.x, 0.]
        } else if next <= 0. {
            [0., self.z]
        } else {
            [sign * self.x * end.sin(), -sign * self.z * end.cos()]
        };
        let extra = (next - end).abs() * 0.5;
        v.view.at = [
            x as f32 + px + extra * v.dir[0],
            y as f32 + 0.14,
            z as f32 + pz + extra * v.dir[1],
        ];
        v.view.yaw = v.dir[0].atan2(v.dir[1]);
    }
}
/// On a level T, the isolated branch curves toward the south/east by
/// default and north/west under power. A cart entering the loose branch
/// continues toward the connected side.
fn junction_bend(
    w: &mut World,
    machines: &Machines,
    [x, y, z]: Cell,
    cart: &Vehicle,
    path: RailPath,
) -> Option<RailBend> {
    let mut arms = path.links.map(|l| l.is_some());
    if arms.iter().filter(|v| **v).count() != 3 {
        return path.bend;
    }
    let split = if arms[0] && arms[1] { 0 } else { 1 };
    let [cx, _, cz] = cart.view.at;
    let offset = [cx - x as f32 - 0.5, cz - z as f32 - 0.5];
    // Once on the arc, the cart's quadrant identifies the chosen arm,
    // even across a save or a lever flip while the cart is turning.
    let negative = if offset[0] != 0. && offset[1] != 0. {
        offset[split] < 0.
    } else {
        // Sample power only on entry. A loose-arm cart already crossing
        // straight through the switch must stay on that line.
        let travel = cart.rail_travel(w.get(x, y, z).is_waterlogged());
        let from = [cx - cart.dir[0] * travel, cz - cart.dir[1] * travel].map(|v| v.floor() as i32);
        if from == [x, z] {
            return None;
        }
        let selected_negative = path.bend.map_or_else(
            || machines.adjacent(w, [x, y, z]) > 0,
            |bend| [bend.x, bend.z][split] < 0.,
        );
        let center = [x, z][split];
        if from[split] != center && (from[split] < center) != selected_negative {
            return None;
        }
        selected_negative
    };
    arms[2 * split + usize::from(!negative)] = false;
    RailBend::from_neighbors(arms)
}
#[test]
fn carts_follow_all_four_bends_in_either_direction() {
    for sx in [-1, 1] {
        for sz in [-1, 1] {
            for reverse in [false, true] {
                let mut w = World::new(7);
                let (mut from, mut to) = ([sx, 115, 0], [0, 115, sz]);
                if reverse {
                    std::mem::swap(&mut from, &mut to);
                }
                for cell in [from, [0, 115, 0], to] {
                    w.set(cell[0], cell[1], cell[2], Block::Rail);
                }
                let mut fleet = Fleet::default();
                let mut machines = Machines::default();
                let look = [-from[0] as f32, 0., -from[2] as f32];
                let cart = fleet
                    .launch(&mut w, VehicleKind::FurnaceCart, from, look)
                    .unwrap();
                fleet.fuel(cart, look);
                for t in 0..24 {
                    fleet.tick(&mut w, &mut machines, &[[0., 115., 0.]], t);
                }
                assert_eq!(cell(fleet.views().next().unwrap().at), to);
                assert!(RailBend::from_neighbors([sx == 1, sx == -1, sz == 1, sz == -1]).is_some());
                w.set(to[0], to[1], to[2], Block::Air);
                assert!(
                    RailBend::from_neighbors(CARDINAL.map(|[x, z]| rail(w.get(x, 115, z))))
                        .is_none()
                );
            }
        }
    }
}
const FURNACE_CHARGE: u16 = 3_600;
const FURNACE_CAPACITY: u16 = 32_000;
const FURNACE_SPEED: f32 = 4. / 20.;

fn cell(p: Point) -> Cell {
    p.map(|n| n.floor() as i32)
}
fn d2(p: Point, q: Point) -> f32 {
    (0..3).map(|a| (p[a] - q[a]).powi(2)).sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VehicleKind {
    Boat,
    Cart,
    ChestCart,
    FurnaceCart,
    HopperCart {
        enabled: bool,
    },
    ChestBoat(u16),
    WoodBoat(u16),
    TntCart,
    CommandCart,
    /// Command-only. The simulation above the fleet resolves egg identities.
    SpawnerCart {
        egg: Option<u16>,
    },
}
impl VehicleKind {
    pub fn seat_count(self) -> usize {
        match self {
            Self::Boat | Self::WoodBoat(_) => 2,
            Self::Cart | Self::ChestBoat(_) => 1,
            _ => 0,
        }
    }
    /// Height of the rider's hip joint relative to the model origin.
    pub fn seat_hip(self, _index: usize) -> f32 {
        match self {
            Self::WoodBoat(641) | Self::ChestBoat(631) => 0.30,
            Self::Cart => 0.34,
            _ => 0.39,
        }
    }
    pub fn boat(self) -> bool {
        matches!(self, Self::Boat | Self::WoodBoat(_) | Self::ChestBoat(_))
    }
    pub fn fixed_slots(self) -> bool {
        matches!(self, Self::ChestBoat(_) | Self::ChestCart) || self.hopper()
    }
    pub fn from_item(id: u16) -> Option<Self> {
        match id {
            333 => Some(Self::Boat),
            632..=641 => Some(Self::WoodBoat(id)),
            621..=631 => Some(Self::ChestBoat(id)),
            328 => Some(Self::Cart),
            342 => Some(Self::ChestCart),
            343 => Some(Self::FurnaceCart),
            407 => Some(Self::TntCart),
            836 => Some(Self::CommandCart),
            408 => Some(Self::HopperCart { enabled: true }),
            _ => None,
        }
    }
    pub fn item(self) -> u16 {
        match self {
            Self::Boat => 333,
            Self::ChestBoat(id) | Self::WoodBoat(id) => id,
            Self::Cart | Self::SpawnerCart { .. } => 328,
            Self::ChestCart => 342,
            Self::FurnaceCart => 343,
            Self::HopperCart { .. } => 408,
            Self::TntCart => 407,
            Self::CommandCart => 836,
        }
    }
}
/// Distance from the simulation seat anchor to a seated player's eye.
pub const SEATED_EYE: f32 = 1.285 - 0.45;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VehicleView {
    pub id: u64,
    pub kind: VehicleKind,
    pub at: Point,
    pub yaw: f32,
}
impl VehicleView {
    /// Use the same ray for a replicated vehicle and its authoritative fleet.
    pub fn target_distance(self, eye: Point, look: Point, reach: f32) -> Option<f32> {
        if !self.kind.boat() {
            return contact::cart_hit(self.at, eye, look, reach);
        }
        let d = [
            self.at[0] - eye[0],
            self.at[1] + 0.32 - eye[1],
            self.at[2] - eye[2],
        ];
        let depth = d.iter().zip(look).map(|(a, b)| a * b).sum::<f32>();
        let ofs = (0..3)
            .map(|i| (d[i] - depth * look[i]).powi(2))
            .sum::<f32>();
        ((0.0..=reach).contains(&depth) && ofs < 0.65).then_some(depth)
    }

    /// Simulation feet, shared by stage direction and live riders. The bow
    /// points down local +Z. Cargo occupies the back of a chest boat.
    pub fn seat(self, index: usize) -> Option<Point> {
        if index >= self.kind.seat_count() {
            return None;
        }
        let z = match self.kind {
            VehicleKind::Cart => 0.,
            VehicleKind::ChestBoat(_) => 0.24,
            _ if index == 0 => 0.22,
            _ => -0.38,
        };
        let [x, y, w] = self.at;
        Some([x + z * self.yaw.sin(), y + 0.45, w + z * self.yaw.cos()])
    }

    /// The rear passenger extends past the hull. Check actual block shapes
    /// at each rotated seat. A cart rider fits in a two-block-high tunnel.
    fn seats_clear(self, w: &mut World, count: usize) -> bool {
        use crate::player::{HALF, block_shape};
        use glam::{IVec3, Vec3};

        (0..count).all(|i| {
            let Some(feet) = self.seat(i) else {
                return false;
            };
            let p = Vec3::from(feet);
            let low = p - Vec3::new(HALF, 0., HALF) + Vec3::splat(0.0001);
            let high = p + Vec3::new(HALF, SEATED_EYE + 0.25, HALF) - Vec3::splat(0.0001);
            let (a, b) = (low.floor().as_ivec3(), high.floor().as_ivec3());
            for x in a.x..=b.x {
                for z in a.z..=b.z {
                    for y in a.y - 1..=b.y {
                        let block = w.get(x, y, z);
                        if block == Block::Air || (y < a.y && !block.tall_barrier()) {
                            continue;
                        }
                        let cell = IVec3::new(x, y, z);
                        let base = cell.as_vec3();
                        if matches!(
                            block,
                            b if b.is_fire() || b.is_lava() || matches!(b,Block::NetherPortal | Block::EndPortal)
                        ) || block_shape(w, cell, block, true)
                            .parts()
                            .iter()
                            .any(|part| part.overlaps(low - base, high - base))
                        {
                            return false;
                        }
                    }
                }
            }
            true
        })
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Vehicle {
    view: VehicleView,
    dir: [f32; 2],
    speed: f32,
    // Sample once per simulation tick. Fleet saves pending boat strokes by seat.
    #[serde(skip)]
    push: [f32; 2],
    #[serde(skip)]
    oars: Option<[f32; 2]>,
    #[serde(skip)]
    turn: f32,
    #[serde(skip)]
    paddles: Paddles,
    // A link is sampled each tick. The fall survives cutting it and saving.
    #[serde(skip)]
    sling: Option<Point>,
    #[serde(skip)]
    aloft: bool,
    #[serde(skip)]
    submerged: u8,
    #[serde(skip)]
    eject: bool,
    #[serde(skip)]
    hurt: u8,
    /// Loaded simulation ticks since launch or the most recent rail pulse.
    #[serde(skip)]
    command_ticks: u8,
    #[serde(skip)]
    motion: contact::Motion,
    // Private to each engine, fuse or spawner. Only a furnace supplies
    // traction. A zero spawn delay retries the next active tick.
    fuel: u16,
    cargo: Vec<(u16, u64, u8)>,
    #[serde(deserialize_with = "Option::deserialize")]
    rider: Option<u64>,
    // Human-readable checkpoints append a separate passenger table.
    #[serde(skip)]
    passenger: Option<(u64, u64)>,
    #[serde(skip)]
    mob_driver: bool,
    last_ridden: u64,
}
#[derive(Debug, Clone, Default)]
pub struct Fleet {
    next: u64,
    crafts: Vec<Vehicle>,
}

impl Vehicle {
    fn index(&self, ticket: u64) -> Option<usize> {
        if self.rider == Some(ticket) {
            Some(0)
        } else if self.passenger.is_some_and(|(id, _)| id == ticket) {
            Some(1)
        } else {
            None
        }
    }
    fn powered_engine(&self) -> bool {
        self.view.kind == VehicleKind::FurnaceCart && self.fuel > 0
    }
    fn accepts_mob(&self) -> bool {
        match self.view.kind {
            VehicleKind::Cart => self.rider.is_none() && !self.eject,
            kind => {
                kind.boat()
                    && !self.aloft
                    && self.submerged == 0
                    && (self.rider.is_none()
                        || (self.mob_driver && self.passenger.is_none() && kind.seat_count() == 2))
            }
        }
    }
    fn release_driver(&mut self) {
        self.mob_driver = false;
        self.oars = None;
        self.paddles = Paddles::Idle;
        self.rider = self.passenger.take().map(|(id, time)| {
            self.last_ridden = time;
            id
        });
        self.push = [0.; 2];
    }
}
/// Studio can board the rear seat alone. A live crew boards front first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seats {
    pub front: bool,
    pub rear: bool,
}
impl Seats {
    pub const FRONT: Self = Self {
        front: true,
        rear: false,
    };
    pub const BOTH: Self = Self {
        front: true,
        rear: true,
    };
    pub const REAR: Self = Self {
        front: false,
        rear: true,
    };
    pub fn count(self) -> u8 {
        u8::from(self.front) + u8::from(self.rear)
    }
}

/// Visible seat and drive information. Passenger identities and fuel stay
/// with the host, including when a cart is paused in a distant chunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RideState {
    pub seats: Seats,
    pub drive: Drive,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Drive {
    #[default]
    Idle,
    Rowing(Paddles),
    Powered,
    Fuse {
        flashes: u8,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paddles {
    #[default]
    Idle,
    Forward,
    Left,
    Right,
    Reverse,
}

impl RideState {
    pub fn staged(kind: VehicleKind, seats: Seats, moving: bool) -> Self {
        let drive = if kind.boat() && seats.front {
            Drive::Rowing(if moving {
                Paddles::Forward
            } else {
                Paddles::Idle
            })
        } else {
            Drive::Idle
        };
        Self { seats, drive }
    }
    pub fn powered(self) -> bool {
        self.drive == Drive::Powered
    }
    pub fn paddles(self) -> Paddles {
        if let Drive::Rowing(stroke) = self.drive {
            stroke
        } else {
            Paddles::Idle
        }
    }
    pub fn flashes(self) -> u8 {
        if let Drive::Fuse { flashes } = self.drive {
            flashes
        } else {
            0
        }
    }
    pub fn valid(self, kind: VehicleKind) -> bool {
        (!self.seats.rear || self.seats.front)
            && usize::from(self.seats.count()) <= kind.seat_count()
            && match self.drive {
                Drive::Idle => true,
                Drive::Powered => kind == VehicleKind::FurnaceCart,
                Drive::Rowing(_) => kind.boat() && self.seats.front,
                Drive::Fuse { flashes } => {
                    kind == VehicleKind::TntCart && (1..=16).contains(&flashes)
                }
            }
    }
}

/// Snapshot the moving cage while the simulation checks the current
/// world and nearby residents. It may no longer be here after a removal.
#[derive(Clone, Copy)]
pub struct SpawnerClock {
    slot: usize,
    id: u64,
    pub cell: Cell,
    pub egg: u16,
    pub delay: u16,
}

impl Fleet {
    pub fn spawner_clocks(&self) -> impl Iterator<Item = SpawnerClock> + '_ {
        self.crafts.iter().enumerate().filter_map(|(slot, v)| {
            let VehicleKind::SpawnerCart { egg: Some(egg) } = v.view.kind else {
                return None;
            };
            Some(SpawnerClock {
                slot,
                id: v.view.id,
                cell: cell(v.view.at),
                egg,
                delay: v.fuel,
            })
        })
    }

    pub fn set_spawn_delay(&mut self, clock: SpawnerClock, ticks: u16) {
        if let Some(v) = self.crafts.get_mut(clock.slot)
            && v.view.id == clock.id
            && matches!(v.view.kind, VehicleKind::SpawnerCart { egg: Some(_) })
        {
            v.fuel = ticks.min(799);
        }
    }

    pub fn occupied_views(&self) -> impl Iterator<Item = (VehicleView, RideState)> + '_ {
        self.crafts.iter().map(|v| {
            let seats = Seats {
                front: v.rider.is_some(),
                rear: v.passenger.is_some(),
            };
            let drive = if v.view.kind.boat() && v.rider.is_some() {
                Drive::Rowing(v.paddles)
            } else if v.powered_engine() {
                Drive::Powered
            } else if v.view.kind == VehicleKind::TntCart && v.fuel != 0 {
                Drive::Fuse {
                    flashes: v.fuel.div_ceil(5) as u8,
                }
            } else {
                Drive::Idle
            };
            (v.view, RideState { seats, drive })
        })
    }
    pub fn views(&self) -> impl Iterator<Item = VehicleView> + '_ {
        self.crafts.iter().map(|v| v.view)
    }
    /// Vehicles and seats take consecutive tickets. New carts always get
    /// a higher number, even after a vehicle has been removed.
    pub fn last_issued_ticket(&self) -> u64 {
        self.next
    }
    pub fn launch(
        &mut self,
        w: &mut World,
        kind: VehicleKind,
        p: Cell,
        look: Point,
    ) -> Option<u64> {
        let at = if kind.boat() {
            if !boat_surface(w.get(p[0], p[1], p[2])) {
                return None;
            }
            let at = boat_position(w, p);
            boat::room(w, at, false)?;
            at
        } else {
            let path = RailPath::in_world(w, p)?;
            [
                p[0] as f32 + 0.5,
                p[1] as f32 + 0.14 + path.height(0.5, 0.5),
                p[2] as f32 + 0.5,
            ]
        };
        self.launch_at(kind, at, look)
    }

    /// A dispenser launches only over open water. Keep the bow a quarter
    /// block farther out than a hand placement and check the entire hull
    /// there before issuing a ticket. The fleet owns the actual waterline.
    pub fn dispense_boat(
        &mut self,
        w: &mut World,
        kind: VehicleKind,
        surface: Cell,
        direction: Cell,
    ) -> Option<u64> {
        if !kind.boat()
            || !matches!(direction, [-1 | 1, 0, 0] | [0, -1 | 1, 0] | [0, 0, -1 | 1])
            || !w.get(surface[0], surface[1], surface[2]).is_water()
        {
            return None;
        }
        let look = direction.map(|d| d as f32);
        let mut at = boat_position(w, surface);
        at[0] += look[0] * 0.25;
        at[2] += look[2] * 0.25;
        boat::room(w, at, false)?;
        self.launch_at(kind, at, look)
    }

    fn launch_at(&mut self, kind: VehicleKind, at: Point, look: Point) -> Option<u64> {
        if self.crafts.len() >= 1024
            || self.views().any(|v| {
                d2(v.at, at) < 0.65
                    || kind.boat() && v.kind.boat() && boat::close(v.at, at)
                    || !kind.boat()
                        && !v.kind.boat()
                        && (at[1] - v.at[1]).abs() < 0.7
                        && [0, 2]
                            .into_iter()
                            .all(|k| (at[k] - v.at[k]).abs() < 2. * CART_HALF_WIDTH)
            })
        {
            return None;
        }
        self.next = self.next.checked_add(1)?;
        let dir = if look[0].abs() > look[2].abs() {
            [look[0].signum(), 0.]
        } else {
            [0., look[2].signum()]
        };
        self.crafts.push(Vehicle {
            view: VehicleView {
                id: self.next,
                kind,
                at,
                yaw: dir[0].atan2(dir[1]),
            },
            dir,
            speed: 0.,
            push: [0.; 2],
            oars: None,
            turn: 0.,
            paddles: Paddles::Idle,
            sling: None,
            aloft: false,
            submerged: 0,
            eject: false,
            hurt: 0,
            command_ticks: 0,
            motion: Default::default(),
            fuel: if matches!(kind, VehicleKind::SpawnerCart { egg: Some(_) }) {
                20
            } else {
                0
            },
            cargo: if matches!(kind, VehicleKind::ChestBoat(_) | VehicleKind::ChestCart) {
                vec![cargo::EMPTY; cargo::CHEST_CART_SLOTS]
            } else if kind.hopper() {
                vec![cargo::EMPTY; 5]
            } else {
                vec![]
            },
            rider: None,
            passenger: None,
            mob_driver: false,
            last_ridden: 0,
        });
        Some(self.next)
    }
    /// Pick the closest unobstructed craft in the aimed ray.
    pub fn target(&self, eye: Point, look: Point, reach: f32) -> Option<VehicleView> {
        self.target_except(eye, look, reach, None)
    }
    pub fn target_except(
        &self,
        eye: Point,
        look: Point,
        reach: f32,
        ticket: Option<u64>,
    ) -> Option<VehicleView> {
        self.crafts
            .iter()
            .filter(|v| ticket.is_none_or(|id| v.index(id).is_none()))
            .map(|v| v.view)
            .filter_map(|v| v.target_distance(eye, look, reach).map(|d| (d, v)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }
    /// Claim in boarding order. Boarding the back seat never cancels a stroke.
    pub fn board(&mut self, id: u64, time: u64) -> Option<u64> {
        let v = self.crafts.iter_mut().find(|v| v.view.id == id)?;
        if v.aloft
            || v.passenger.is_some()
            || usize::from(v.rider.is_some()) >= v.view.kind.seat_count()
        {
            return None;
        }
        self.next = self.next.checked_add(1)?;
        if v.rider.is_some() {
            v.passenger = Some((self.next, time));
        } else {
            v.rider = Some(self.next);
            v.mob_driver = false;
            v.eject = false;
            v.last_ridden = time;
            v.push = [0.; 2];
        }
        Some(self.next)
    }
    /// Only an empty boat or a boat with a non-player controller can
    /// pick up another mob. An ordinary cart can take one mob,
    /// including a mob pushed into it or landing in it while stopped.
    pub fn pickup_candidates(&self) -> impl Iterator<Item = VehicleView> + '_ {
        self.pickup_contacts().map(|(view, _)| view)
    }
    /// The extra reach applies to rolling carts after direct contact.
    pub fn pickup_contacts(&self) -> impl Iterator<Item = (VehicleView, f32)> + '_ {
        self.crafts.iter().filter(|v| v.accepts_mob()).map(|v| {
            let reach = if v.view.kind == VehicleKind::Cart && v.speed.abs() >= 0.1 {
                0.2
            } else {
                0.
            };
            (v.view, reach)
        })
    }
    /// Unlike a player, a second mob must leave the first one in front.
    /// Check contact and clearance before issuing either kind of ticket.
    pub fn board_mob(&mut self, w: &mut World, id: u64, time: u64) -> Option<(u64, Point)> {
        let v = self
            .crafts
            .iter()
            .find(|v| v.view.id == id && v.accepts_mob())?;
        if v.view.kind.boat() {
            boat::room(w, v.view.at, false)?;
        } else if activator::contact(w, v.view.at) == Some(true) {
            return None;
        }
        if !v.view.seats_clear(w, 1 + usize::from(v.rider.is_some())) {
            return None;
        }
        let ticket = self.board(id, time)?;
        Some((ticket, self.follow_mob(ticket, time)?))
    }
    pub fn board_cart(&mut self, w: &mut World, id: u64, time: u64) -> Option<u64> {
        let cart = self
            .views()
            .find(|v| v.id == id && v.kind == VehicleKind::Cart)?;
        if !cart.seats_clear(w, 1) {
            return None;
        }
        self.board(id, time)
    }
    /// A peer snapshot identifies seats by position, with 0.001 tolerance
    /// per axis. A matching ticket is for exit planning only, never boarding.
    pub fn occupied_seat_at(&self, feet: Point) -> Option<u64> {
        self.crafts.iter().find_map(|v| {
            let matches = |index| {
                v.view
                    .seat(index)
                    .is_some_and(|p| glam::Vec3::from(p).abs_diff_eq(feet.into(), 0.001))
            };
            v.rider
                .filter(|_| matches(0))
                .or_else(|| v.passenger.map(|(ticket, _)| ticket).filter(|_| matches(1)))
        })
    }

    /// A departure can promote a passenger after it already moved this tick.
    /// Reading the final position must not renew a lease or apply controls.
    pub fn rider_position(&self, ticket: u64) -> Option<Point> {
        self.crafts
            .iter()
            .find_map(|v| v.view.seat(v.index(ticket)?))
    }
    pub fn follow_mob(&mut self, ticket: u64, time: u64) -> Option<Point> {
        let v = self.crafts.iter_mut().find(|v| v.index(ticket).is_some())?;
        let i = v.index(ticket)?;
        if i == 0 {
            v.last_ridden = time;
            v.mob_driver = true;
        } else {
            v.passenger = Some((ticket, time));
        }
        v.view.seat(i)
    }
    pub fn rider_view(&self, ticket: u64) -> Option<VehicleView> {
        self.crafts
            .iter()
            .find(|v| v.index(ticket).is_some())
            .map(|v| v.view)
    }
    pub fn rider_kind(&self, ticket: u64) -> Option<VehicleKind> {
        self.rider_view(ticket).map(|v| v.kind)
    }
    pub fn dismount(&mut self, ticket: u64) {
        if let Some(v) = self.crafts.iter_mut().find(|v| v.index(ticket).is_some()) {
            if v.rider == Some(ticket) {
                v.release_driver();
            } else {
                v.passenger = None;
            }
        }
    }
    /// Applied paddle state belongs to the driver, never the second seat.
    pub fn rowing(&self, ticket: u64) -> bool {
        self.crafts.iter().any(|v| {
            v.rider == Some(ticket) && v.view.kind.boat()
                // Host melee runs after controls but before the fleet tick.
                && v.oars.map_or(v.paddles != Paddles::Idle, |axes| axes != [0.; 2])
        })
    }
    /// Keep the bow independent of camera yaw. Only the controlling seat
    /// supplies impulses and only a world tick consumes a sample.
    pub fn control_boat(&mut self, ticket: u64, axes: [f32; 2], time: u64) {
        if let Some(v) = self
            .crafts
            .iter_mut()
            .find(|v| v.rider == Some(ticket) && v.view.kind.boat())
        {
            v.last_ridden = time;
            let axes = axes.map(|a| if a.is_finite() { a.clamp(-1., 1.) } else { 0. });
            // A press and release can both arrive between 20 Hz ticks.
            if axes != [0.; 2] || v.oars.is_none() {
                v.oars = Some(axes);
            }
        }
    }
    pub fn steer(&mut self, ticket: u64, look: Point, forward: bool, time: u64) -> Option<Point> {
        let v = self.crafts.iter_mut().find(|v| v.index(ticket).is_some())?;
        if v.rider != Some(ticket) {
            v.passenger = Some((ticket, time));
            return v.view.seat(1);
        }
        v.last_ridden = time;
        if v.view.kind == VehicleKind::Cart {
            v.push = if forward { [look[0], look[2]] } else { [0.; 2] };
        } else if v.oars.is_some() {
            return v.view.seat(0);
        } else if forward {
            let len = look[0].hypot(look[2]).max(0.001);
            v.dir = [look[0] / len, look[2] / len];
            v.push = v.dir;
        } else {
            v.push = [0.; 2];
        }
        v.view.seat(0)
    }
    /// Sample one contact per world tick, even with multiple input substeps.
    /// Reject teleports and stationary overlap, including a recent dismount.
    pub fn push_carts(&mut self, from: Point, feet: Point) {
        let dx = feet[0] - from[0];
        let dz = feet[2] - from[2];
        let walking = dx.hypot(dz);
        if !(0.001..=0.4).contains(&walking) || (feet[1] - from[1]).abs() > 1. {
            return;
        }
        for v in &mut self.crafts {
            let at = v.view.at;
            let (x, z) = (at[0] - feet[0], at[2] - feet[2]);
            if !v.view.kind.boat()
                && !v.powered_engine()
                && PressureBody::Player.overlaps(feet, PressureBody::Cart, at)
                && dx * x + dz * z > 0.
            {
                // Push along the line of centers. Repeated contacts build
                // up to walking speed without capping faster coasting.
                let distance = x.hypot(z);
                if distance >= 0.01 {
                    let along = if x * v.dir[0] + z * v.dir[1] > 0. {
                        v.speed
                    } else {
                        0.
                    };
                    let impulse =
                        (contact::WALK_IMPULSE / distance.max(1.)).min((walking - along).max(0.));
                    v.motion
                        .walk_into(glam::Vec2::new(x, z) * (impulse / distance));
                }
            }
        }
    }
    pub fn fuel(&mut self, id: u64, look: Point) -> bool {
        let Some(v) = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind == VehicleKind::FurnaceCart)
        else {
            return false;
        };
        // The caller spends a whole fuel item on success. Refuse a
        // partial refill before changing either fuel or heading.
        // Legacy tanks above the limit keep every paid tick but cannot
        // take another charge until there is room in the normal tank.
        if v.fuel > FURNACE_CAPACITY - FURNACE_CHARGE {
            return false;
        }
        v.fuel += FURNACE_CHARGE;
        v.dir = if look[0].abs() > look[2].abs() {
            [look[0].signum(), 0.]
        } else {
            [0., look[2].signum()]
        };
        true
    }
    pub fn store(&mut self, id: u64, item: u16, meta: u64, limit: u8) -> bool {
        let Some(v) = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind.has_storage())
        else {
            return false;
        };
        if item == 0 || limit == 0 {
            return false;
        }
        // Automation scans physical slots from left to right, including gaps.
        for slot in v.storage_mut() {
            if *slot == cargo::EMPTY {
                *slot = (item, meta, 1);
                return true;
            }
            if slot.0 == item && slot.1 == meta && slot.2 < limit {
                slot.2 += 1;
                return true;
            }
        }
        false
    }
    /// Block hoppers scan physical slots, preserving all empty positions.
    pub fn take_cargo_if(
        &mut self,
        id: u64,
        accept: impl FnMut(u16, u64) -> bool,
    ) -> Option<(u16, u64)> {
        let cart = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind.has_storage())?;
        cargo::take(&mut cart.cargo, accept)
    }

    /// Read-only access for the save layer's item identity checks.
    pub fn stored_stacks(&self) -> impl Iterator<Item = (u16, u64, u8)> + '_ {
        self.crafts.iter().flat_map(|v| {
            v.cargo
                .iter()
                .copied()
                .filter(|s| !v.view.kind.fixed_slots() || *s != cargo::EMPTY)
        })
    }
    /// Cargo is stored outside the survival inventory. Apply its save
    /// migration in place without unloading the cart.
    pub fn migrate_item_metadata(&mut self, migrate: impl Fn(u16, u64, u8) -> u64) {
        let Ok(()) = self.try_migrate_item_metadata(|id, meta, count| {
            Ok::<_, std::convert::Infallible>(migrate(id, meta, count))
        });
    }

    /// Check and migrate deserialized cargo in one pass. On error the
    /// caller discards the incomplete load, including any migrated slots.
    pub fn try_migrate_item_metadata<E>(
        &mut self,
        migrate: impl Fn(u16, u64, u8) -> Result<u64, E>,
    ) -> Result<(), E> {
        for vehicle in &mut self.crafts {
            for (id, meta, count) in &mut vehicle.cargo {
                if vehicle.view.kind.fixed_slots() && (*id, *meta, *count) == cargo::EMPTY {
                    continue;
                }
                *meta = migrate(*id, *meta, *count)?;
            }
        }
        Ok(())
    }
    pub fn unload(&mut self, id: u64) -> Option<(u16, u64, u8)> {
        self.unload_if(id, |_| true)
    }
    /// Leave the top stack and the order of the cargo intact on refusal.
    pub fn unload_if(
        &mut self,
        id: u64,
        accept: impl FnOnce((u16, u64, u8)) -> bool,
    ) -> Option<(u16, u64, u8)> {
        let cargo = &mut self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind == VehicleKind::ChestCart)?
            .cargo;
        let slot = cargo.iter_mut().rev().find(|slot| **slot != cargo::EMPTY)?;
        if !accept(*slot) {
            return None;
        }
        Some(std::mem::replace(slot, cargo::EMPTY))
    }
    pub fn break_vehicle(&mut self, id: u64) -> Vec<(u16, u64, u8)> {
        let Some(i) = self.crafts.iter().position(|v| v.view.id == id) else {
            return vec![];
        };
        let mut v = self.crafts.swap_remove(i);
        if v.view.kind.fixed_slots() {
            v.cargo.retain(|s| *s != cargo::EMPTY);
        }
        // Breaking a privileged device recovers only the chassis.
        let item = if v.view.kind == VehicleKind::CommandCart {
            328
        } else {
            v.view.kind.item()
        };
        v.cargo.push((item, 0, 1));
        v.cargo
    }
    pub fn tick(&mut self, w: &mut World, m: &mut Machines, players: &[Point], time: u64) {
        self.tick_with_pads(w, m, players, time, |w, [x, y, z]| {
            w.set(x, y, z, Block::Air);
        });
    }

    /// The survival layer supplies ordinary plant harvesting. Standalone
    /// fleet simulations can advance the world without an item inventory.
    pub fn tick_with_pads(
        &mut self,
        w: &mut World,
        m: &mut Machines,
        players: &[Point],
        time: u64,
        uproot: impl FnMut(&mut World, Cell),
    ) {
        self.tick_with_limits(w, m, players, time, uproot, |_| 64);
        self.activators(w, players);
    }

    /// Resolve stack capacities from the gameplay catalog for loaded drag.
    /// The caller samples activators after updating the redstone network.
    pub fn tick_with_limits(
        &mut self,
        w: &mut World,
        m: &mut Machines,
        players: &[Point],
        time: u64,
        mut uproot: impl FnMut(&mut World, Cell),
        limit: impl Fn(u16) -> u8,
    ) {
        let mut boats: Vec<_> = self
            .views()
            .filter(|v| v.kind.boat())
            .map(|v| (v.id, v.at))
            .collect();
        // Only occupied chunks are simulated. Coordinates and motion persist on eviction.
        for v in &mut self.crafts {
            v.motion.begin(v.view.at, v.powered_engine());
            let walking = v.motion.take_walk();
            let mut push = std::mem::take(&mut v.push);
            let sling = v.sling.take();
            if !players.iter().any(|&p| d2(p, v.view.at) < 128. * 128.) {
                continue;
            }
            v.hurt = v.hurt.saturating_sub(1);
            if v.passenger.is_some_and(|(_, t)| time.saturating_sub(t) > 5) {
                v.passenger = None;
            }
            if v.rider.is_some() && time.saturating_sub(v.last_ridden) > 5 {
                v.release_driver();
                push = [0.; 2];
            }
            let p = cell(v.view.at);
            if v.view.kind.boat() {
                if v.carry(w, &mut boats, sling) {
                    continue;
                }
                let [x, y, z] = p;
                if w.get(x, y + 1, z).is_water() {
                    v.submerged = v.submerged.saturating_add(1);
                    if v.submerged >= 60 {
                        v.passenger = None;
                        v.release_driver();
                        push = [0.; 2];
                    }
                } else {
                    v.submerged = 0;
                }
                v.sail(w, &mut boats, push != [0.; 2], &mut uproot);
                continue;
            } else {
                let driven = v.powered_engine();
                if driven {
                    v.fuel -= 1;
                }
                let level = [p[1], p[1] - 1, p[1] + 1]
                    .into_iter()
                    .find(|&y| rail(w.get(p[0], y, p[2])));
                let Some(y) = level else {
                    v.off_track(w);
                    continue;
                };
                let track = w.get(p[0], y, p[2]);
                let here = [p[0], y, p[2]];
                let path = RailPath::at(here, track, |[x, y, z]| w.get(x, y, z));
                v.motion.on_rail(
                    y as f32
                        + 0.14
                        + path.height(v.view.at[0] - p[0] as f32, v.view.at[2] - p[2] as f32),
                );
                // Resolve switch entry before controls change the incoming velocity.
                let bend = if track.launch_id() == 66 {
                    junction_bend(w, m, here, v, path)
                } else {
                    path.bend
                };
                let brake = track.launch_id() == 27 && !track.rail_powered();
                if driven {
                    v.speed = FURNACE_SPEED;
                } else {
                    // A slow rider can start a stopped cart on an unpowered
                    // rail. In the absence of thrust it brakes to rest.
                    let starting = brake
                        && v.rider.is_some()
                        && v.speed < 0.1
                        && path.edges().any(|[x, _, z]| {
                            (push[0] * x as f32 + push[1] * z as f32).abs() > 0.001
                        });
                    // Outside contact applies to occupied carts too. Only a
                    // rider can steer against it or start through the brake.
                    path.propel(v, walking, false);
                    path.propel(v, push, true);
                    v.speed = match track {
                        _ if brake && !starting => {
                            if v.speed < 0.03 {
                                0.
                            } else {
                                v.speed * 0.5
                            }
                        }
                        _ if !brake && track.launch_id() == 27 => (v.speed + 0.06).min(0.4),
                        _ => v.speed,
                    };
                }
                if v.speed == 0. && path.rise().is_none() {
                    // Keep the parked cart at the floor after a rail edit.
                    // Projecting it onto a bend would slide it sideways.
                    path.align(w, here, &mut v.view.at);
                    continue;
                }
                if let Some(bend) = bend {
                    bend.advance(v, here, w, path);
                    if !driven && (track.launch_id() != 27 || brake) {
                        v.coast(track.is_waterlogged(), &limit);
                    }
                    path.align(w, here, &mut v.view.at);
                    continue;
                }
                if track.launch_id() == 211 {
                    let along_x = path.along_x();
                    if (along_x && v.dir[0] == 0.) || (!along_x && v.dir[1] == 0.) {
                        v.dir = path
                            .rise()
                            .map_or(if along_x { [1., 0.] } else { [0., 1.] }, |rise| {
                                rise.map(|d| -d as f32)
                            });
                    }
                }
                let candidate = path
                    .edges()
                    .filter_map(|[dx, _, dz]| {
                        let dot = dx as f32 * v.dir[0] + dz as f32 * v.dir[1];
                        (dot >= 0.).then_some((dot, [dx, dz]))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, [mut dx, mut dz])) = candidate else {
                    v.end_of_track(w, here);
                    path.align(w, here, &mut v.view.at);
                    continue;
                };
                if !driven
                    && !brake
                    && let Some(up) = path.rise()
                {
                    if up == [dx, dz] {
                        // Gravity can carry an uphill cart through rest.
                        // Only reverse onto a connected downhill piece.
                        let remaining = v.speed - 0.006;
                        if remaining < 0. && path.edges().any(|[x, _, z]| [x, z] == [-dx, -dz]) {
                            dx = -dx;
                            dz = -dz;
                            v.speed = -remaining;
                        } else {
                            v.speed = remaining.max(0.);
                        }
                    } else {
                        v.speed = (v.speed + 0.012).min(0.4);
                    }
                }
                v.dir = [dx as f32, dz as f32];
                if dx == 0 {
                    v.view.at[0] = p[0] as f32 + 0.5;
                } else {
                    v.view.at[2] = p[2] as f32 + 0.5;
                }
                let travel = v.rail_travel(track.is_waterlogged());
                v.view.at[0] += v.dir[0] * travel;
                v.view.at[2] += v.dir[1] * travel;
                if !driven && (track.launch_id() != 27 || brake) {
                    v.coast(track.is_waterlogged(), &limit);
                }
                path.align(w, here, &mut v.view.at);
            }
            v.view.yaw = v.dir[0].atan2(v.dir[1]);
        }
        self.resolve_contacts(w);
        // Sample the position visible at the end of this step, including
        // bends, stops and parked vehicles outside the motion radius.
        for v in self.views() {
            let body = if v.kind.boat() {
                PressureBody::Boat
            } else {
                PressureBody::Cart
            };
            m.press(w, v.at, body, time);
        }
    }
}
