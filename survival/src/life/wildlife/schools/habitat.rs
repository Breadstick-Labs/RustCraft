use super::*;
use rustcraft_voxel::climate::Biome;

/// Earlier ocean saves and newly classified warm oceans keep the
/// same four regional catchments, including at negative coordinates.
fn habitat(w: &World, x: i32, z: i32, roll: u64) -> Option<Creature> {
    use Creature::*;
    match w.surface(x, z).biome {
        Biome::River | Biome::FrozenRiver => Some(Salmon),
        Biome::Ocean | Biome::WarmOcean => {
            let zone = rustcraft_voxel::climate::ocean_zone(w.seed(), x.into(), z.into());
            Some(match zone {
                0 if roll & 1 == 0 => Salmon,
                0 | 1 => Cod,
                2 => match roll % 45 {
                    0..=24 => TropicalFish,
                    25..=34 => Pufferfish,
                    _ => Cod,
                },
                _ if roll % 40 < 25 => TropicalFish,
                _ => Pufferfish,
            })
        }
        _ => None,
    }
}

fn column(w: &mut World, [x, y, z]: Cell) -> bool {
    (50..=63).contains(&y)
        && terrain::breathable_water(w.get(x, y + 1, z))
        && [y, y - 1].into_iter().all(|h| {
            let b = w.get(x, h, z);
            terrain::breathable_water(b) || b.is_waterlogged()
        })
}

impl Life {
    pub(in crate::life::wildlife) fn spawn_school(
        &mut self,
        w: &mut World,
        feet: Point,
        seed: u64,
    ) {
        if !self.rules.spawn_animals || !w.generator().is_overworld() || self.entities.len() >= 256
        {
            return;
        }
        let count = self
            .entities
            .iter()
            .filter(|e| {
                matches!(e.body, Body::Creature(k) if k.fish()) && dist(e.at, feet) <= 40. * 40.
            })
            .count();
        let room = 16usize.saturating_sub(count).min(256 - self.entities.len());
        if room == 0 {
            return;
        }
        let [px, _, pz] = cell(feet);
        let mut draw = mix(seed ^ 0x149b_7cf0);
        for _ in 0..4 {
            draw = mix(draw.wrapping_add(1));
            let angle = (draw & 255) as f32 * std::f32::consts::TAU / 256.;
            let range = 12. + ((draw >> 8) % 13) as f32;
            let x = px + (angle.sin() * range).round() as i32;
            let z = pz + (angle.cos() * range).round() as i32;
            let roll = draw >> 16;
            let Some(kind) = habitat(w, x, z, roll) else {
                continue;
            };
            let Some(y) = (50..=63)
                .map(|i| 50 + ((i + ((draw >> 24) % 14) as i32) % 14))
                .find(|&y| column(w, [x, y, z]))
            else {
                continue;
            };
            let desired = match kind {
                Creature::Cod => 3 + (roll >> 8) % 4,
                Creature::Salmon => 1 + (roll >> 8) % 5,
                Creature::Pufferfish => 1 + (roll >> 8) % 3,
                _ => 8,
            };
            let mut left = room.min(desired as usize);
            let common = mix(draw);
            for n in 0..24 {
                draw = mix(draw.wrapping_add(1));
                let [sx, sy, sz] = if n == 0 {
                    [x, y, z]
                } else {
                    [
                        x + (draw % 7) as i32 - 3,
                        y + ((draw >> 8) % 3) as i32 - 1,
                        z + ((draw >> 16) % 7) as i32 - 3,
                    ]
                };
                if habitat(w, sx, sz, roll) != Some(kind) || !column(w, [sx, sy, sz]) {
                    continue;
                }
                // Named varieties school together. Uncommon reef markings
                // vary individually, as do the sizes within a salmon run.
                let variant = if kind == Creature::TropicalFish && !common.is_multiple_of(10) {
                    common
                } else if kind == Creature::TropicalFish {
                    draw - draw % 10
                } else {
                    draw
                };
                let fish = Fish::draw(kind, variant).unwrap();
                let at = [sx as f32 + 0.5, sy as f32, sz as f32 + 0.5];
                let mob = Mob {
                    appearance: if kind == Creature::Pufferfish {
                        Puff::Full as u8
                    } else {
                        fish.appearance()
                    },
                    ..Mob::unowned(kind, at, false)
                };
                if self.spawn_room(w, mob) {
                    self.fish_arrival(at, fish, 3, false);
                    left -= 1;
                    if left == 0 {
                        break;
                    }
                }
            }
            break;
        }
    }
}

#[test]
fn reef_zone_retains_every_signed_school_boundary_and_all_prior_weights() {
    use crate::environment::mix;
    use rustcraft_voxel::{Generator, climate::ocean_zone};
    let points = [
        i32::MIN,
        -193,
        -192,
        -191,
        -98,
        -97,
        -96,
        -95,
        -1,
        0,
        1,
        95,
        96,
        97,
        191,
        192,
        i32::MAX,
    ];
    for seed in [0, 17, 79, u64::MAX] {
        for x in points {
            for z in points {
                let zone = mix(seed
                    ^ (x.div_euclid(96) as u64).rotate_left(32)
                    ^ u64::from(z.div_euclid(96) as u32))
                    % 4;
                assert_eq!(
                    u64::from(ocean_zone(seed, x.into(), z.into())),
                    zone,
                    "{x} {z}"
                );
            }
        }
    }
    let old = World::with_generator(79, Generator::LushCaves);
    let fresh = World::with_generator(79, Generator::Reefs);
    assert_eq!(old.surface(152, 8).biome, Biome::Ocean);
    assert_eq!(fresh.surface(152, 8).biome, Biome::WarmOcean);
    for roll in 0..360 {
        let a = habitat(&old, 152, 8, roll);
        assert_eq!(habitat(&fresh, 152, 8, roll), a);
        assert!(matches!(
            a,
            Some(Creature::TropicalFish | Creature::Pufferfish)
        ));
    }
}
