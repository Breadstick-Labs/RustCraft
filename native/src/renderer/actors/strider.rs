//! A shore changes the visible hide, never a saved coat or a saddle.
use super::{Body, Creature::Strider, CreatureModel, Entity};
#[cfg(test)]
use rustcraft_voxel::Block;
use rustcraft_voxel::World;

fn dry(world: &World, [x, y, z]: [f32; 3]) -> bool {
    let x = x.floor() as i32;
    let z = z.floor() as i32;
    let feet = y.floor() as i32;
    let below = (y - 0.2).floor() as i32;
    let cool = |height| {
        world
            .loaded_block([x, height, z])
            .is_some_and(|b| !b.is_lava())
    };
    // An absent column cannot establish a cold shore.
    cool(feet) && (feet == below || cool(below))
}

pub(super) fn chill(
    model: &mut CreatureModel,
    world: &World,
    animal: &Entity,
    mount: Option<&Entity>,
) -> bool {
    let (CreatureModel::Adult(Strider, code) | CreatureModel::Young(Strider, code)) = model else {
        return false;
    };
    // A calf can grow up in this seat. Either animal touching lava
    // keeps the passenger warm, but only the lower one warms the mount.
    let cold = dry(world, animal.at)
        && !mount.is_some_and(|m| {
            matches!(m.body, Body::Creature(Strider)) && m.health > 0 && !dry(world, m.at)
        });
    *code = (*code & 16) | u8::from(cold);
    cold
}

pub(super) fn shiver(tick: u64, id: u64) -> f32 {
    // A small alternating yaw around the existing vertical axis keeps the
    // feet under the saddle. Phase neighbors independently at the tick rate.
    let phase = (tick.wrapping_add(id) & 3) as usize;
    [-0.028, -0.012, 0.028, 0.012][phase]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::life::{Creature::Pigman, Jockey, Life, horses::HorseView};

    fn animal(body: Body) -> Entity {
        let mut life = Life::default();
        life.entity([8.5, 116., 6.5], body, 20);
        life.entities.pop().unwrap()
    }

    #[test]
    fn strider_shore_tracks_visible_lava_without_streaming_or_touching_other_animals() {
        let mut w = World::new(4);
        let mut e = animal(Body::Creature(Strider));
        let mut key = CreatureModel::Adult(Strider, 16);
        assert!(!chill(&mut key, &w, &e, None));
        assert_eq!(w.loaded_count(), 0);
        w.set(8, 116, 6, Block::Air);
        for (surface, cold) in [
            (Block::Lava, false),
            (Block::Stone, true),
            (Block::MagmaBlock, true),
            (Block::FlowingLava, false),
            (Block::LavaFlow6, false),
            (Block::FallingLava, false),
            (Block::Air, true),
        ] {
            w.set(8, 115, 6, surface);
            assert_eq!(chill(&mut key, &w, &e, None), cold);
            assert!(key == CreatureModel::Adult(Strider, 16 | u8::from(cold)));
        }
        w.set(8, 116, 6, Block::Lava);
        assert!(!chill(&mut key, &w, &e, None));
        e.at[1] = 117.1;
        assert!(!chill(&mut key, &w, &e, None));
        e.at[1] = 117.25;
        assert!(chill(&mut key, &w, &e, None));
        let pig = animal(Body::Creature(Pigman));
        let mut model = CreatureModel::of(&pig).unwrap();
        let unchanged = model;
        assert!(!chill(&mut model, &w, &pig, Some(&e)));
        assert!(model == unchanged);
    }

    #[test]
    fn strider_shore_inherits_heat_until_separation_at_both_rider_ages() {
        let mut w = World::new(4);
        w.set(8, 116, 6, Block::Air);
        w.set(8, 117, 6, Block::Air);
        let parent = animal(Body::Creature(Strider));
        let mut passenger = animal(Body::Young(Strider));
        passenger.id = parent.id + 1;
        passenger.at[1] += 1.7;
        let mut view = HorseView::default();
        view.jockeys.push(Jockey {
            mount: parent.id,
            rider: passenger.id,
        });
        for body in [Body::Young(Strider), Body::Creature(Strider)] {
            passenger.body = body;
            let mut key = CreatureModel::of(&passenger).unwrap();
            let actors = [parent.clone(), passenger.clone()];
            let mount = super::super::jockey_mount(&passenger, Some(&view), &actors).unwrap();
            for (surface, cold) in [
                (Block::Lava, false),
                (Block::Stone, true),
                (Block::Lava, false),
            ] {
                w.set(8, 115, 6, surface);
                assert_eq!(chill(&mut key, &w, &passenger, Some(mount)), cold);
                assert!(chill(&mut key, &w, &passenger, None));
            }
        }
        for tick in [0, 1, 11, u64::MAX] {
            let turn = shiver(tick, passenger.id);
            assert!(turn.abs() > 0. && turn.abs() < 0.03);
            assert_eq!(turn, -shiver(tick.wrapping_add(2), passenger.id));
        }
    }

    #[test]
    fn strider_shore_both_looks_change_color_and_frown_within_the_same_bounds() {
        let mut w = World::new(4);
        w.set(8, 116, 6, Block::Air);
        for body in [Body::Creature(Strider), Body::Young(Strider)] {
            let e = animal(body);
            for ornate in [false, true] {
                let mut model = CreatureModel::of(&e).unwrap();
                let mut mesh = |surface| {
                    w.set(8, 115, 6, surface);
                    chill(&mut model, &w, &e, None);
                    let mut vertices = Vec::new();
                    model.append_with_style(&mut vertices, [0.; 3], ornate);
                    vertices
                };
                let warm = mesh(Block::Lava);
                let cold = mesh(Block::Stone);
                let back = mesh(Block::FlowingLava);
                assert!(cold.len() > warm.len());
                assert_eq!(back.len(), warm.len());
                assert!(
                    back.iter()
                        .zip(&warm)
                        .all(|(a, b)| a.pos == b.pos && a.color == b.color && a.tile == b.tile)
                );
                let tint = |mesh: &[crate::terrain::Vertex]| {
                    // The back of the head is all hide, clear of eyes and bristles.
                    let back = mesh
                        .iter()
                        .max_by(|a, b| a.pos[2].total_cmp(&b.pos[2]))
                        .unwrap();
                    back.color[0] - back.color[2]
                };
                assert!(tint(&warm) > 0. && tint(&cold) < 0.);
                for axis in 0..3 {
                    let limits = |mesh: &[crate::terrain::Vertex]| {
                        mesh.iter()
                            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                                (lo.min(v.pos[axis]), hi.max(v.pos[axis]))
                            })
                    };
                    assert_eq!(limits(&warm), limits(&cold));
                }
            }
        }
    }
}
