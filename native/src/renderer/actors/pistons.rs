//! A stroke occupies two 50 ms steps. The host has already committed
//! the terrain edit, so this pose never pushes an actor a second time.
use super::{ActorFrame, Columns, MAX_OFFSETS, Vertex, interpolate};
use crate::{avatars, renderer::PistonCells, terrain};
use glam::Vec3;
use rustcraft_voxel::{
    Block, World,
    machines::{DeviceEvent, DeviceSound},
    shape,
};

struct Stroke {
    motor: Block,
    head: [i32; 3],
    facing: [i32; 3],
    extending: bool,
    first: bool,
}

impl Stroke {
    fn read(world: &World, now: u64, event: DeviceEvent) -> Option<Self> {
        let DeviceSound::Piston(extending) = event.sound else {
            return None;
        };
        let age = now.wrapping_sub(event.tick);
        if age > 1 {
            return None;
        }
        let motor = world.loaded_block(event.at)?;
        if !matches!(motor.launch_id(), 29 | 33) {
            return None;
        }
        let facing = motor.device_front()?;
        let mut head = event.at;
        for (coord, delta) in head.iter_mut().zip(facing) {
            *coord = coord.checked_add(delta)?;
        }
        // Never replace a neighbor's head, a pulled payload or a later edit.
        let expected = if extending {
            Block::piston_head(facing)
        } else {
            Block::Air
        };
        if world.loaded_block(head)? != expected {
            return None;
        }
        Some(Self {
            motor,
            head,
            facing,
            extending,
            first: age == 0,
        })
    }

    fn direction(&self) -> Vec3 {
        Vec3::from(self.facing.map(|v| v as f32))
    }

    fn short(&self) -> bool {
        self.first == self.extending
    }

    fn draw(&self, vertices: &mut Vec<Vertex>) -> [f32; 4] {
        let direction = self.direction();
        let progress = if self.first {
            0.5
        } else if self.extending {
            1.
        } else {
            0.
        };
        let origin = Vec3::from(self.head.map(|v| v as f32)) + direction * (progress - 1.);
        let block = Block::piston_head(self.facing);
        for (index, part) in shape::item(block).parts().iter().enumerate() {
            let mut lo = Vec3::from(part.min.map(f32::from));
            let mut hi = Vec3::from(part.max.map(f32::from));
            if index == 1 && !self.short() {
                // The long shaft extends four texels into the motor.
                lo -= direction.max(Vec3::ZERO) * 4.;
                hi -= direction.min(Vec3::ZERO) * 4.;
            }
            let first = vertices.len();
            avatars::cuboid(
                vertices,
                [0.; 3],
                0.,
                ((hi + lo) * 0.5).to_array(),
                ((hi - lo) * 0.5).to_array(),
                [1.; 3],
            );
            for (side, face) in vertices[first..]
                .as_chunks_mut::<6>()
                .0
                .iter_mut()
                .enumerate()
            {
                let axis = side / 2;
                let positive = side % 2 == 1;
                let outer = index == 0 && self.facing[axis] == if positive { 1 } else { -1 };
                let material = if outer { self.motor } else { block };
                let tile = terrain::part_tile(
                    material,
                    part,
                    terrain::part_face(material, part, axis, positive),
                );
                for vertex in face {
                    vertex.color = terrain::color(material, axis, positive);
                    vertex.project_face(axis);
                    vertex.pos = (origin + Vec3::from(vertex.pos) / 16.).to_array();
                    vertex.tile = tile | terrain::MINIATURE;
                }
            }
        }
        // The moving vertex shader blends from the prior position into this one.
        (direction * if self.extending { -0.5 } else { 0.5 })
            .extend(0.)
            .to_array()
    }
}

pub(super) fn append(
    vertices: &mut Vec<Vertex>,
    offsets: &mut Vec<[f32; 4]>,
    columns: &Columns,
    frame: &ActorFrame<'_>,
) -> PistonCells {
    let mut cells = PistonCells::default();
    let mut count = 0;
    for &event in frame.devices.iter() {
        if count == cells.len() || offsets.len() >= MAX_OFFSETS {
            break;
        }
        let Some(stroke) = Stroke::read(frame.world, frame.tick, event) else {
            continue;
        };
        if cells[..count].iter().any(|c| c[..3] == stroke.head) {
            continue;
        }
        let [x, y, z] = stroke.head;
        cells[count] = [x, y, z, 1];
        count += 1;
        let first = vertices.len();
        let offset = stroke.draw(vertices);
        columns.illuminate_at(&mut vertices[first..], stroke.head.map(|v| v as f32 + 0.5));
        interpolate(&mut vertices[first..], offsets, offset);
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    #[test]
    fn both_motors_travel_in_half_steps_and_only_shorten_next_to_the_base() {
        let mut world = World::with_generator(64, Generator::End);
        let at = [-513, 122, 512];
        let [x, y, z] = at;
        let center = Vec3::from(at.map(|v| v as f32 + 0.5));
        for motor in [Block::Piston, Block::StickyPiston] {
            for dir in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
                world.set(x, y, z, motor.facing(dir.to_array()));
                let [a, b, c] = (center + dir).floor().as_ivec3().to_array();
                for extending in [true, false] {
                    let head = Block::piston_head(dir.as_ivec3().to_array());
                    world.set(a, b, c, if extending { head } else { Block::Air });
                    let event = DeviceEvent {
                        at,
                        tick: 7,
                        sound: DeviceSound::Piston(extending),
                    };
                    assert!(Stroke::read(&world, 6, event).is_none());
                    assert!(Stroke::read(&world, 9, event).is_none());
                    let mut previous = if extending { 0.5 } else { 1.5 };
                    for age in 0..2 {
                        let stroke = Stroke::read(&world, 7 + age, event).unwrap();
                        assert_eq!(stroke.short(), extending == (age == 0));
                        let mut vertices = vec![];
                        let [dx, dy, dz, flag] = stroke.draw(&mut vertices);
                        assert_eq!(vertices.len(), 72);
                        for rod in &vertices[36..] {
                            assert_eq!(terrain::tile_index(rod.tile), 34 * 3 + 2);
                        }
                        assert_eq!(flag, 0.);
                        let tile = u32::from(motor.launch_id()) * 3 + 1;
                        let mut plate = vertices
                            .iter()
                            .filter(|v| terrain::tile_index(v.tile) == tile);
                        let front = Vec3::from(plate.next().unwrap().pos);
                        assert_eq!(plate.count(), 5);
                        assert_eq!((front + Vec3::new(dx, dy, dz) - center).dot(dir), previous);
                        previous += if extending { 0.5 } else { -0.5 };
                        assert_eq!((front - center).dot(dir), previous);
                    }
                }
                world.set(a, b, c, Block::Air);
            }
        }
    }

    #[test]
    fn a_stale_retraction_cannot_cover_a_pulled_payload_or_another_motor() {
        let mut world = World::with_generator(64, Generator::End);
        let at = [-513, 122, 512];
        let event = DeviceEvent {
            at,
            sound: DeviceSound::Piston(false),
            tick: u64::MAX,
        };
        world.set(-513, 122, 512, Block::StickyPistonEast);
        for block in [Block::Stone, Block::PistonHeadNorth, Block::PistonHeadEast] {
            world.set(-512, 122, 512, block);
            assert!(Stroke::read(&world, 0, event).is_none());
        }
        world.set(-512, 122, 512, Block::Air);
        assert!(Stroke::read(&world, 0, event).is_some());
        world.set(-513, 122, 512, Block::Stone);
        assert!(Stroke::read(&world, 0, event).is_none());
    }
}
