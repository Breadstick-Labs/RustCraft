use super::*;
use crate::avatars::{append_explorer, append_peer};
use rustcraft_survival::{Stack, life::combat::spear::OffhandSpear};

fn swimmer() -> Peer {
    let mut peer = Peer {
        gesture: Default::default(),
        armor: [0; 4],
        held: None,
        offhand_spear: None,
        swing: 0,
        weapon_pose: None,
        sneak: false,
        pitch: 0.,
        skin: None,
        name: "Guest".to_owned(),
        feet: [-17.5, -29., 8.5],
        yaw: 0.,
    };
    peer.gesture.swimming = true;
    peer
}

fn pose(peer: &Peer, tick: u64) -> Vec<Vertex> {
    let mut out = vec![];
    // Looking back and changing direction can leave a stale walking yaw.
    append_explorer(&mut out, peer, 2, 0.54, peer.yaw - 1.1, false, Some(tick));
    out
}

fn center(box_vertices: &[Vertex]) -> Vec3 {
    box_vertices.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / box_vertices.len() as f32
}

#[test]
fn the_swimmer_leads_with_the_head_and_keeps_both_skin_layers_in_clearance() {
    let mut peer = swimmer();
    let feet = Vec3::from(peer.feet);
    for yaw in [0., 1.1, -FRAC_PI_2] {
        peer.yaw = yaw;
        let forward = Quat::from_rotation_y(-yaw) * -Vec3::Z;
        for pitch in [-1.5, 0., 1.5] {
            peer.pitch = pitch;
            for tick in 0..PERIOD {
                let mesh = pose(&peer, tick);
                assert_eq!(mesh.len(), 10 * 72);
                for v in &mesh {
                    let height = v.pos[1] - feet.y;
                    assert!((0.0..=SWIM_HEIGHT).contains(&height), "{tick} {height}");
                    assert_eq!(crate::terrain::tile_index(v.tile), 402);
                }
                let head = center(&mesh[..72]) - feet;
                assert!(head.dot(forward) > 0.62);
                let face = &mesh[..6];
                assert!(face.iter().any(|v| v.pos[1] < feet.y + SWIM_EYE));
                assert!(face.iter().any(|v| v.pos[1] > feet.y + SWIM_EYE));
                assert!((center(face) - feet).dot(forward) > 0.85);
            }
        }
    }
}

#[test]
fn the_stroke_alternates_opposite_hands_and_kicks_on_a_repeatable_clock() {
    let peer = swimmer();
    let boxes = |tick| {
        let mesh = pose(&peer, tick);
        let (boxes, tail) = mesh.as_chunks::<72>();
        assert!(tail.is_empty());
        boxes
            .iter()
            .map(|vertices| center(vertices))
            .collect::<Vec<_>>()
    };
    // Head, torso, then thigh, boot, upper arm and forearm for each side.
    let start = boxes(0);
    assert_eq!(start, boxes(PERIOD));
    let opposite = boxes(PERIOD / 2);
    assert!(start[9].z + 0.8 < start[5].z);
    assert!(opposite[5].z + 0.8 < opposite[9].z);
    let pull = boxes(PERIOD / 4);
    let recovery = boxes(PERIOD * 3 / 4);
    assert!(pull[9].y < pull[5].y && pull[7].y > pull[3].y);
    assert!(recovery[9].y > recovery[5].y && recovery[7].y < recovery[3].y);
    for side in [-1., 1.] {
        for tick in 0..PERIOD {
            let phase = tick as f32 * TAU / PERIOD as f32;
            for [a, b, c] in [
                stroke(Quat::IDENTITY, phase, side, &peer, 0.),
                kick(Quat::IDENTITY, phase, side),
            ] {
                assert!((a.distance(b) - LINK).abs() < 1e-4);
                assert!((b.distance(c) - LINK).abs() < 1e-4);
            }
        }
    }
}

#[test]
fn armor_and_each_grip_turn_with_the_swimmer_at_signed_coordinates() {
    let mut peer = swimmer();
    let bare = pose(&peer, 3).len();
    peer.armor = [310, 311, 312, 313];
    let dressed = pose(&peer, 3).len();
    for pitch in [-1.5, 1.5] {
        peer.pitch = pitch;
        for tick in 0..PERIOD {
            assert!(
                pose(&peer, tick)
                    .iter()
                    .all(|v| { (0.0..=SWIM_HEIGHT).contains(&(v.pos[1] - peer.feet[1])) })
            );
        }
    }
    peer.pitch = 0.;
    peer.held = Some(Stack::one(278));
    let tool = pose(&peer, 3).len();
    peer.offhand_spear = Some(OffhandSpear {
        item: 536,
        pose: Some(12),
    });
    let loaded = pose(&peer, 3);
    assert!(bare < dressed && dressed < tool && tool < loaded.len());
    let feet = Vec3::from(peer.feet);
    peer.yaw = 1.2;
    let turn = Quat::from_rotation_y(-peer.yaw);
    let turned = pose(&peer, 3);
    assert_eq!(loaded.len(), turned.len());
    for (before, after) in loaded.iter().zip(&turned) {
        assert_eq!((before.color, before.tile), (after.color, after.tile));
        let offset = turn * (Vec3::from(before.pos) - feet);
        assert!((feet + offset).abs_diff_eq(after.pos.into(), 1e-4));
    }
    peer.armor[0] = 4256;
    let mut mesh = vec![];
    let [face, hat] = append(&mut mesh, &peer, 2, 3);
    assert!(!hat.is_empty());
    assert!(center(&mesh[hat]).distance(center(&mesh[face])) < 0.05);
}

#[test]
fn sleep_and_seat_geometry_take_priority_over_a_lingering_swim_flag() {
    let mut peer = swimmer();
    let draw = |peer: &Peer, seated| {
        let mut mesh = vec![];
        if seated {
            append_explorer(&mut mesh, peer, 2, 0., 0., true, None);
        } else {
            append_peer(&mut mesh, peer, 2, 0.);
        }
        mesh.into_iter().map(|v| v.pos).collect::<Vec<_>>()
    };
    for seated in [true, false] {
        peer.gesture.bed = (!seated).then_some(([-18, -29, 8], [-18, -29, 9]));
        peer.gesture.swimming = false;
        let before = draw(&peer, seated);
        peer.gesture.swimming = true;
        assert_eq!(before, draw(&peer, seated));
    }
}
