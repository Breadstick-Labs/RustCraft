use super::*;

fn raised(l: &mut Life, delay: u64) -> Vec<Point> {
    let mut out = Vec::new();
    for _ in 0..=delay {
        let start = l.entities.len();
        l.waves(&[]);
        out.extend(l.entities[start..].iter().filter(|e| jaws(e)).map(|e| e.at));
        l.time += 1;
    }
    out
}

#[test]
fn a_line_can_step_down_once_or_rise_over_the_foot_of_a_wall() {
    use Block::*;
    let (_, mut w) = arena();
    let origin = [6.32, Y as f32, 7.64];
    let target = [9.82, Y as f32, 7.64];
    for (base, support, at, head, rise) in [
        (Air, Air, Air, Air, None),
        (Stone, Air, Air, Air, Some(-1.)),
        (Stone, OakSlab, Air, Air, Some(-0.5)),
        (Stone, UpperOakSlab, Air, Air, Some(0.)),
        (Stone, Fence, Air, Air, Some(0.5)),
        (Stone, Farmland, Air, Air, Some(-0.0625)),
        (Stone, Stone, OakSlab, Air, Some(0.5)),
        (Stone, Stone, MossCarpet, Air, Some(0.0625)),
        (Stone, Stone, Fence, Air, Some(1.5)),
        (Stone, Stone, Stone, Air, Some(1.)),
        (Stone, Stone, Stone, Stone, Some(2.)),
        (Stone, Stone, Torch, Air, Some(0.)),
    ] {
        let mut l = Life::default();
        for (j, block) in [Stone, base, support, at, head].into_iter().enumerate() {
            w.set(11, Y - 3 + j as i32, 7, block);
        }
        l.waves.fangs(&w, l.time, origin, target, None);
        // The fourth eruption stays on the chosen floor even after edits.
        raised(&mut l, 2);
        reload(&mut l);
        w.set(11, Y - 1, 7, Air);
        let result = raised(&mut l, 0);
        assert_eq!(
            result.first().map(|p| p[1] - Y as f32),
            rise,
            "{base:?} {support:?} {at:?} {head:?}"
        );
    }
}

#[test]
fn unsupported_partial_blocks_do_not_supply_a_floor_on_their_own() {
    use Block::*;
    let (_, mut w) = arena();
    for (b, solid) in [
        (OakSlab, false),
        (Fence, false),
        (Farmland, false),
        (Leaves, false),
        (Ice, true),
        (UpperOakSlab, true),
        (Stone, true),
    ] {
        let mut l = Life::default();
        w.set(5, Y - 2, 0, Air);
        w.set(5, Y - 1, 0, b);
        l.waves.fangs(&w, 0, point(0, 0), point(3, 0), None);
        assert_eq!(
            raised(&mut l, 15).len(),
            if solid { 16 } else { 15 },
            "{b:?}"
        );
    }
}

#[test]
fn all_sixteen_marks_need_streamed_support_and_never_load_a_neighbor() {
    use rustcraft_voxel::Generator;
    for (x, dir) in [(6.32, 1.), (9.68, -1.)] {
        for loaded in [false, true] {
            let mut w = World::with_generator(7, Generator::Void);
            let mut l = Life::default();
            let span = if !loaded {
                0..16
            } else if dir > 0. {
                0..32
            } else {
                -16..16
            };
            for i in span {
                w.set(i, Y - 1, 7, Block::Stone);
            }
            let edge = if dir > 0. { 15 } else { 0 };
            w.set(edge, Y, 7, Block::Fence);
            let count = w.loaded_count();
            let start = [x, Y as f32, 7.64];
            l.waves
                .fangs(&w, 0, start, [x + dir * 6., start[1], start[2]], None);
            assert_eq!(w.loaded_count(), count);
            let marks = raised(&mut l, 15);
            assert_eq!(marks.len(), if loaded { 16 } else { 7 });
            for (i, p) in marks.iter().enumerate() {
                assert!((p[0] - x - dir * 1.25 * (i + 1) as f32).abs() < 0.001);
                assert!((p[2] - start[2]).abs() < 0.001);
            }
        }
    }
}

#[test]
fn the_three_block_boundary_counts_vertical_separation_and_keeps_ring_delays() {
    let (_, w) = arena();
    // Keep the exact boundary representable at both endpoints.
    let eye = point(0, 0);
    for (dx, dy, ring) in [
        (2.999, 0., true),
        (3., 0., false),
        (3.001, 0., false),
        (2., 2.23, true),
        (2., 2.24, false),
    ] {
        let mut l = Life::default();
        l.waves
            .fangs(&w, 0, eye, [eye[0] + dx, eye[1] + dy, eye[2]], None);
        let first = raised(&mut l, 0);
        assert_eq!(first.len(), if ring { 5 } else { 1 });
        if ring {
            assert!(raised(&mut l, 1).is_empty());
            reload(&mut l);
            let second = raised(&mut l, 0);
            assert_eq!(second.len(), 8);
            for (x, z) in [(0.77259, 2.37763), (2.22754, 1.13493)] {
                assert!(second.iter().any(
                    |p| (p[0] - eye[0] - x).abs() < 0.001 && (p[2] - eye[2] - z).abs() < 0.001
                ));
            }
        } else {
            assert_eq!(raised(&mut l, 14).len(), 15);
        }
    }
}
