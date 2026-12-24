//! A completed transfer lasts four simulation ticks in the renderer. The
//! server's entity has already gone and this mesh has no collision or shadow.
use super::{Columns, MAX_OFFSETS, Vertex, interpolate, pile};
use glam::Vec3;
use rustcraft_survival::life::{Collected, Collection, Point};
use std::collections::VecDeque;

const DURATION: u64 = 4;

pub(super) fn pose(at: Point, id: u64, tick: u64) -> (Point, f32) {
    let phase = (tick % 200) as f32 * std::f32::consts::TAU / 100. + (id % 31) as f32;
    let mut pos = at;
    pos[1] += 0.27 + 0.055 * (phase * 2.).sin();
    (pos, phase)
}

fn position(receipt: &Collection, entity: u64, listener: Point, step: u64) -> (Vec3, f32) {
    let start = Vec3::from(pose(receipt.at, entity, receipt.tick.wrapping_sub(1)).0);
    let feet = if receipt.local {
        listener
    } else {
        receipt.feet
    };
    let target = Vec3::from(feet) + Vec3::Y * 0.9;
    let t = step as f32 / DURATION as f32;
    let travel = t * t;
    (
        start.lerp(target, travel) + Vec3::Y * (0.8 * t * (1. - t)),
        1. - 0.72 * travel,
    )
}

#[derive(Default)]
pub(super) struct Pulls(VecDeque<(u64, Collection)>);

impl Pulls {
    pub(super) fn push(&mut self, now: u64, receipt: Collection) {
        if matches!(receipt.kind, Collected::Item { complete: true, .. }) {
            if self.0.len() == 32 {
                self.0.pop_front();
            }
            self.0.push_back((now, receipt));
        }
    }

    pub(super) fn append(
        &mut self,
        vertices: &mut Vec<Vertex>,
        offsets: &mut Vec<[f32; 4]>,
        columns: &Columns,
        now: u64,
        listener: Point,
    ) {
        self.0
            .retain(|(start, _)| now.wrapping_sub(*start) < DURATION);
        for &(start, receipt) in &self.0 {
            let Collected::Item { entity, stack, .. } = receipt.kind else {
                continue;
            };
            let step = now - start;
            let (prior, _) = position(&receipt, entity, listener, step);
            let (pos, scale) = position(&receipt, entity, listener, step + 1);
            let first = vertices.len();
            pile(
                vertices,
                pos.to_array(),
                pose(receipt.at, entity, now).1,
                stack,
            );
            let mesh = &mut vertices[first..];
            for v in mesh.iter_mut() {
                v.pos = (pos + (Vec3::from(v.pos) - pos) * scale).to_array();
            }
            columns.illuminate_at(mesh, pos.to_array());
            if offsets.len() < MAX_OFFSETS {
                interpolate(mesh, offsets, (prior - pos).extend(0.).to_array());
            }
        }
    }
}

#[test]
fn only_a_complete_transfer_flies_from_the_last_visible_pose_to_its_collector() {
    let item = |complete| Collected::Item {
        entity: 7,
        stack: rustcraft_survival::Stack::one(45),
        complete,
    };
    let mut event = Collection {
        kind: item(false),
        tick: 100,
        at: [1.25, 30., 0.],
        feet: [0., 30., 0.],
        local: true,
    };
    let mut pulls = Pulls::default();
    pulls.push(100, event);
    event.kind = Collected::Experience(1);
    pulls.push(100, event);
    assert!(pulls.0.is_empty());
    event.kind = item(true);
    pulls.push(101, event);
    assert_eq!(pulls.0.len(), 1);
    let moving = [-0.4, 30., 0.];
    assert_eq!(
        position(&event, 7, moving, 0).0.to_array(),
        pose(event.at, 7, 99).0
    );
    for step in 1..=DURATION {
        let (before, size) = position(&event, 7, moving, step - 1);
        let (after, next_size) = position(&event, 7, moving, step);
        assert!(after.x < before.x && next_size < size);
    }
    let end = position(&event, 7, moving, DURATION).0;
    assert!(end.distance(Vec3::new(-0.4, 30.9, 0.)) < 0.001);
    event.local = false;
    assert_eq!(position(&event, 7, moving, DURATION).0.x, 0.);
}
