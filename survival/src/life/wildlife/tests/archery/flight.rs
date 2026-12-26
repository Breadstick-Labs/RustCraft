use super::*;
use rustcraft_voxel::{ChunkPos, Column};

fn shot(l: &mut Life, start: Point, velocity: Point) -> u64 {
    let id = fast_arrow(l, Skeleton);
    let e = l.entities.last_mut().unwrap();
    e.at = start;
    e.body = Body::Missile {
        velocity,
        arrow: true,
    };
    id
}

#[test]
fn missed_arrows_stop_at_each_unloaded_face_without_lodging() {
    for axis in [0, 2] {
        // Include a segment that rounds to 16 even though the exact ray
        // would cross the face just after the end of the step.
        for (from, speed) in [(14.955, 1.045), (15.5, 2.), (0.5, -2.)] {
            for loaded in [true, false] {
                let (mut l, mut w) = arena();
                let mut start = [7.5, 117., 7.5];
                let mut v = [0.; 3];
                start[axis] = from;
                v[axis] = speed;
                let mut end = start;
                end[axis] += speed;
                let [x, _, z] = cell(end);
                let next = ChunkPos::at(x, z);
                if loaded {
                    w.install(next, Column::empty_for(w.generator()));
                } else {
                    w.unload(next);
                }
                let id = shot(&mut l, start, v);
                reload(&mut l);
                l.step_missiles(&mut w, &[Observer::at(point(7, 7))]);
                assert_eq!(w.loaded(next).is_some(), loaded, "{start:?}");
                assert_eq!(mob(&l, id).health > 0, loaded);
                assert_eq!(l.arrow_flights.contains_key(&id), loaded);
                assert!(l.lodged_arrows.is_empty());
                if loaded {
                    assert_eq!(mob(&l, id).at, end);
                }
            }
        }
    }
}

#[test]
fn an_arrow_cannot_skip_streaming_gaps_or_read_past_a_real_contact() {
    let edge = ChunkPos { x: 1, z: 0 };
    let here = Observer::at(point(7, 7));
    for wall in [None, Some(Block::Stone), Some(Block::IronBars)] {
        let (mut l, mut w) = arena();
        w.unload(edge);
        w.install(ChunkPos { x: 1, z: 1 }, Column::empty_for(w.generator()));
        let id = if let Some(block) = wall {
            w.set(15, 117, 7, block);
            shot(&mut l, [14., 117.5, 7.5], [4., 0., 0.])
        } else {
            // Both endpoints are known, but the ray enters (1,0) first.
            shot(&mut l, [15., 117.5, 13.], [4., 0., 4.])
        };
        l.step_missiles(&mut w, &[here]);
        assert_eq!(mob(&l, id).health, 0);
        assert!(w.loaded(edge).is_none());
        if wall.is_some() {
            assert_eq!(l.lodged_arrows.len(), 1);
            assert_eq!(l.lodged_arrows[0].support, [15, 117, 7]);
        } else {
            assert!(l.lodged_arrows.is_empty());
        }
    }
    let (mut l, mut w) = arena();
    w.unload(edge);
    let id = shot(&mut l, [12., 117., 7.5], [5., 0., 0.]);
    l.step_missiles(&mut w, &[here, Observer::at(point(14, 7))]);
    assert!(w.loaded(edge).is_none());
    assert_eq!(l.arrow_flights[&id].pending, Some((l.time, 0)));
    assert!((mob(&l, id).at[0] - 14.2).abs() < 0.001);
}

#[test]
fn a_dormant_arrow_only_restores_its_current_column_when_active() {
    let mut l = Life::default();
    let mut w = World::new(7);
    let start = [14., 117., 7.5];
    let id = shot(&mut l, start, [1.5, 0., 0.]);
    reload(&mut l);
    l.step_missiles(&mut w, &[Observer::at(point(200, 7))]);
    assert_eq!(w.loaded_count(), 0);
    assert_eq!(mob(&l, id).at, start);
    let here = Observer::at(point(7, 7));
    l.step_missiles(&mut w, &[here]);
    assert_eq!(w.loaded_count(), 1);
    assert_eq!(mob(&l, id).at, [15.5, 117., 7.5]);
    reload(&mut l);
    l.step_missiles(&mut w, &[here]);
    assert_eq!(w.loaded_count(), 1);
    assert_eq!(mob(&l, id).health, 0);
}

#[test]
fn a_fence_knot_before_the_edge_still_beats_the_unloaded_face() {
    for blocked in [false, true] {
        let (mut l, mut w) = arena();
        let edge = ChunkPos::at(16, 7);
        w.unload(edge);
        w.set(15, 117, 7, Block::Fence);
        if blocked {
            w.set(14, 117, 7, Block::Stone);
        }
        l.leads = serde_json::from_value(serde_json::json!([{
            "subject":{"Mob":99}, "holder":{"Fence":[15,117,7]},
            "last":[13.,117.,9.], "paid":true
        }]))
        .unwrap();
        // Clip the exposed loop beside the post.
        let id = shot(&mut l, [13., 117.8, 7.34], [4., 0., 0.]);
        l.step_missiles(&mut w, &[Observer::at(point(7, 7))]);
        assert_eq!(mob(&l, id).health, 0);
        assert_eq!(l.leads.is_empty(), !blocked);
        assert_eq!(l.lodged_arrows.is_empty(), !blocked);
        assert!(w.loaded(edge).is_none());
    }
}
