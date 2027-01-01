//! Puffs stay at their emission point when a cart turns, stops or despawns.
//! Use the simulation tick, so peer refreshes can't emit extra particles.
use super::{ActorView, Body, motes::Dust};
use crate::item_art::particles::Particle;
use glam::Vec3;
use rustcraft_voxel::vehicles::VehicleKind;

#[derive(Default)]
pub(super) struct Smoke {
    sources: Vec<(u64, u64)>,
    puffs: Vec<Puff>,
}

struct Puff {
    origin: [f32; 3],
    born: u64,
    phase: f32,
    furnace: bool,
}

impl Smoke {
    pub(super) fn emit(&mut self, e: &ActorView, tick: u64) {
        let Body::Vehicle(kind, _) = e.body else {
            return;
        };
        if e.scripted_ride()
            || (!e.ride().powered() && e.ride().flashes() == 0)
            || !matches!(kind, VehicleKind::FurnaceCart | VehicleKind::TntCart)
        {
            return;
        }
        let furnace = kind == VehicleKind::FurnaceCart;
        let period = if furnace { 4 } else { 2 };
        if let Some((_, last)) = self.sources.iter_mut().find(|(id, _)| *id == e.id) {
            if tick >= *last && tick - *last < period {
                return;
            }
            *last = tick;
        } else {
            self.sources.push((e.id, tick));
        }
        let [x, y, z] = e.at;
        self.puffs.push(Puff {
            origin: [x, y + crate::machine_art::cart_top(kind) + 0.065, z],
            born: tick,
            phase: ((e.id ^ tick) % 257) as f32 * 2.4,
            furnace,
        });
    }
    pub(super) fn append(&mut self, dust: &mut Dust<'_>) {
        let tick = dust.tick;
        self.sources
            .retain(|&(_, last)| tick.checked_sub(last).is_some_and(|age| age < 5));
        self.puffs.retain(|puff| {
            let Some(age) = tick.checked_sub(puff.born) else {
                return false;
            };
            let life = if puff.furnace { 16 } else { 9 };
            if age >= life {
                return false;
            }
            let t = age as f32 / life as f32;
            let phase = puff.phase + 2. * t;
            let shade = (70. + 130. * t) as u8;
            let size = if puff.furnace { 0.09 } else { 0.048 };
            let r = size * (0.6 + 0.6 * (t * std::f32::consts::PI).sin()) * (1. - t * t);
            let drift = 0.035 + 0.15 * t;
            let at = Vec3::from(puff.origin)
                + Vec3::new(phase.cos() * drift, 0.052 * age as f32, phase.sin() * drift);
            dust.mote(
                Particle::Smoke,
                4 * age / life,
                at,
                r * 1.35,
                [shade, shade, shade + 3],
                0.18,
            );

            true
        });
    }
}

#[test]
fn cart_smoke_is_tick_based_and_stays_behind_a_moving_engine() {
    let mut life = crate::avatars::Cast::default();
    let mut trail = Smoke::default();
    let mut mesh = vec![];
    for kind in [VehicleKind::FurnaceCart, VehicleKind::TntCart] {
        life.entity([0.; 3], Body::Vehicle(kind, 0.), 1);
        let e = life.entities.last_mut().unwrap();
        trail.emit(e, 0);
        e.stage_ride(Default::default());
        trail.emit(e, 0);
        assert!(trail.puffs.is_empty());
        use rustcraft_voxel::vehicles::{Drive, RideState};
        e.set_ride(RideState {
            drive: if kind == VehicleKind::FurnaceCart {
                Drive::Powered
            } else {
                Drive::Fuse { flashes: 1 }
            },
            ..Default::default()
        });
        trail.emit(e, 1);
        trail.emit(e, 1);
        assert_eq!(trail.puffs.len(), 1);
        e.at[0] = 3.;
        trail.emit(e, 5);
        trail.append(&mut Dust {
            vertices: &mut mesh,
            tick: 5,
            left: 2,
            eye: Vec3::new(0., 1., 4.),
        });
        assert_eq!(mesh.len(), 12);
        assert!(mesh[..6].iter().all(|v| v.pos[0] < 0.3 && v.pos[1] > 0.72));
        assert!(mesh[6..].iter().all(|v| v.pos[0] > 2.7));
        mesh.clear();
        e.set_ride(Default::default());
        trail.emit(e, 24);
        trail.append(&mut Dust {
            vertices: &mut mesh,
            tick: 24,
            left: 2,
            eye: Vec3::new(0., 1., 4.),
        });
        assert!(mesh.is_empty() && trail.sources.is_empty());
    }
}
