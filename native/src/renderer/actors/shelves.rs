//! Fit a single portable model into each occupied slot. Use the same
//! order as the interaction ray and leave holes where slots are empty.
use super::{ActorFrame, Columns, Vertex, avatars};
use glam::Vec3;
use rustcraft_survival::furnishings::Shelf;
use rustcraft_voxel::Block;

fn display(out: &mut Vec<Vertex>, center: Vec3, block: Block, shelf: &Shelf) {
    if block.launch_id() != shelf.id || !block.is_wood_shelf() {
        return;
    }
    let right = Vec3::from(block.shelf_right().map(|n| n as f32));
    let front = right.cross(Vec3::Y);
    for (slot, &stack) in shelf.slots.iter().enumerate() {
        let Some(stack) = stack else { continue };
        let start = out.len();
        avatars::miniature(out, [0.; 3], 0., stack);
        let model = &mut out[start..];
        if model.is_empty() {
            continue;
        }
        // Normalize the bounds, including off-center attachments and plants.
        // Compress the depth so cubes stand proud without entering the back.
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for v in &*model {
            let p = Vec3::from(v.pos);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let span = hi - lo;
        let scale = 3.875 / span.x.max(span.y).max(0.001);
        let depth = scale.min(2.25 / span.z.max(0.001));
        let at = center + (right * (slot as f32 - 1.) * 5. - front * 3.75) / 16.;
        for v in model {
            let p = Vec3::from(v.pos) - (lo + hi) * 0.5;
            v.pos =
                (at + ((right * p.x + Vec3::Y * p.y) * scale + front * p.z * depth) / 16.).into();
        }
    }
}

pub(super) fn append(vertices: &mut Vec<Vertex>, columns: &Columns, frame: &ActorFrame<'_>) {
    for (&cell, shelf) in &frame.furnishings.shelves {
        let Some(block) = frame.world.loaded_block(cell) else {
            continue;
        };
        let center = cell.map(|v| v as f32 + 0.5);
        let start = vertices.len();
        display(vertices, Vec3::from(center), block, shelf);
        columns.illuminate_at(&mut vertices[start..], center);
    }
}

#[test]
fn shelf_displays_keep_holes_and_follow_the_interaction_ray() {
    use rustcraft_survival::Stack;
    for turn in 0..4 {
        let b = Block::wood_shelf(2, turn, 3, false);
        let right = Vec3::from(b.shelf_right().map(|n| n as f32));
        let front = right.cross(Vec3::Y);
        let mut shelf = Shelf {
            id: b.launch_id(),
            slots: [None; 3],
        };
        let mut out = Vec::new();
        for (i, id) in [260, 57, 278].into_iter().enumerate() {
            shelf.slots = [None; 3];
            shelf.slots[i] = Some(Stack::one(id));
            out.clear();
            display(&mut out, Vec3::ZERO, b, &shelf);
            assert!(!out.is_empty());
            for v in &out {
                let p = Vec3::from(v.pos) * 16.;
                assert!((p.dot(right) - 5. * (i as f32 - 1.)).abs() < 1.94);
                assert!((-4.88..-2.62).contains(&p.dot(front)));
                assert!(p.y.abs() < 1.94);
            }
        }
        out.clear();
        shelf.id += 1;
        display(&mut out, Vec3::ZERO, b, &shelf);
        assert!(out.is_empty());
    }
}
