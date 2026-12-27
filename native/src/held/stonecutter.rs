//! The saw and deck use different texels from the ordinary stone family.
//! Both need object-space UVs throughout a swing or a rotating loose drop.
use super::*;
use crate::terrain::{MINIATURE, tile_index};

#[test]
fn a_portable_cutter_keeps_the_blade_deck_and_frame_on_the_move() {
    let cutter = Stack::one(149);
    let peer = rustcraft_net::Peer {
        session: 0,
        epoch: 0,
        gesture: Default::default(),
        held: Some(cutter),
        feet: [0.; 3],
        armor: [0; 4],
        yaw: 0.,
        pitch: 0.,
        swing: 0,
        offhand_spear: None,
        weapon_pose: None,
        sneak: false,
        name: String::new(),
        skin: None,
    };
    for t in [0., 0.5, 1.] {
        let mut hand = Vec::new();
        Equip::default()
            .view(Some(cutter), None, t, Vec2::ZERO, 1., None)
            .vertices(&mut hand);
        let mut drop = Vec::new();
        crate::avatars::miniature(&mut drop, [2., 3., 4.], t, cutter);
        let mut carried = Vec::new();
        attach(&mut carried, &peer, Quat::IDENTITY, t, 0.);
        for mesh in [&hand, &drop, &carried] {
            for tile in [517, 519, 523] {
                assert!(mesh.iter().any(|v| tile_index(v.tile) == tile));
            }
            let mut blade = false;
            let mut base = false;
            for v in mesh.iter().filter(|v| tile_index(v.tile) == 517) {
                assert_ne!(v.tile & MINIATURE, 0);
                assert!(v.pos.iter().all(|p| p.is_finite()));
                blade |= v.color[1] > 9. / 16.;
                base |= v.color[1] < 9. / 16.;
            }
            assert!(blade && base);
        }
    }
}
