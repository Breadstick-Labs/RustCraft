use super::*;
use rustcraft_survival::{ITEMS, creative, life::Explorer};

#[test]
fn offhand_models_are_visible_in_first_person_and_attached_to_the_left_wrist() {
    let mut a = Explorer::default();
    let main = Some(Stack::one(278));
    let mut peer = rustcraft_net::Peer {
        session: 1,
        epoch: 0,
        gesture: Default::default(),
        armor: [0; 4],
        held: main,
        offhand: None,
        swing: 0,
        weapon_pose: None,
        sneak: false,
        pitch: 0.,
        skin: None,
        name: "Tester".into(),
        feet: [0.; 3],
        yaw: 0.,
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut mesh = Vec::new();
    for stack in ITEMS
        .iter()
        .map(|d| d.fresh())
        .chain(creative::variants())
        .chain((0..creative::PALETTE.len()).filter_map(creative::stack))
        .filter(|s| seen.insert((s.id, s.meta)))
    {
        a.gear.offhand = Some(stack);
        peer.offhand = a.offhand_view();
        assert!(peer.offhand.is_some() && peer.valid(), "{stack:?}");
        mesh.clear();
        let arm = arm_angles(&peer, 0.).1;
        attach_left(&mut mesh, &peer, Quat::IDENTITY, arm, 0.);
        assert!(!mesh.is_empty(), "{stack:?}");
        assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
        let center = mesh.iter().map(|v| v.pos[0]).sum::<f32>() / mesh.len() as f32;
        assert!(center < 0., "{stack:?}: {center}");
        for aspect in [9. / 16., 16. / 9.] {
            let hand = Equip::default().view(main, None, 0., Vec2::ZERO, aspect, None);
            let mut right = Vec::new();
            hand.vertices(&mut right);
            mesh.clear();
            hand.with_offhand(peer.offhand).vertices(&mut mesh);
            let (left, unchanged) = mesh.split_at(mesh.len() - right.len());
            assert!(unchanged.iter().zip(&right).all(|(a, b)| a.pos == b.pos));
            assert!(!left.is_empty(), "{stack:?}");
            let (low, high) = tests::projected_extents(left, aspect);
            assert!(
                low.x < 0.5 && high.x > 0. && low.y < 1. && high.y > 0.,
                "{stack:?}, {aspect}: {low:?}..{high:?}"
            );
        }
    }
}
