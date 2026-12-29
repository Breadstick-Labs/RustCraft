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
            Equip::default()
                .view_hands((main, None), peer.offhand, 0., Vec2::ZERO, aspect, None)
                .vertices(&mut mesh);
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

#[test]
fn offhand_equip_height_tracks_each_wrist_and_refreshes_charge_without_lowering() {
    let mut equip = Equip::default();
    let main = Some(Stack::one(278));
    let first = Some(Stack::one(532));
    equip.main.advance(main, 1.);
    equip.off.advance(first, 1.);
    let loaded = Some(Stack::charged_crossbow());
    assert!(equip.off.advance(loaded, 0.05));
    assert_eq!(equip.off.visible, loaded);
    assert_eq!(equip.off.lift, 1.);
    let torch = Some(Stack {
        count: 3,
        ..Stack::one(50)
    });
    for lift in [0.6, 0.2] {
        assert!(equip.main.advance(main, 0.05));
        assert!(!equip.off.advance(torch, 0.05));
        assert_eq!(equip.off.visible, loaded);
        assert!((equip.off.lift - lift).abs() < 0.001);
        assert_eq!(equip.main.lift, 1.);
    }
    assert!(equip.off.advance(torch, 0.05));
    assert_eq!(equip.off.visible, torch);
    assert_eq!(equip.off.lift, 0.);
    assert!(!equip.main.advance(None, 0.05));
    assert!(equip.off.advance(Some(Stack::one(50)), 0.05));
    assert_eq!(equip.off.lift, 0.4);
    assert_eq!(equip.off.visible, Some(Stack::one(50)));
}

#[test]
fn offhand_visibility_follows_draw_charge_and_use_hand() {
    let view = |main, pose, stack, left_pose, eating: Option<bool>| {
        let left = Offhand {
            stack,
            pose: left_pose,
            active: eating == Some(true),
        };
        let mut hand =
            Equip::default().view_hands((Some(main), pose), Some(left), 0., Vec2::ZERO, 1., None);
        hand.meal = eating.map(|_| 0.5);
        hand.hands_to_render()
    };
    let apple = Stack::one(260);
    let charged = Stack::charged_crossbow();
    for weapon in [Stack::one(261), Stack::one(532)] {
        assert_eq!(view(weapon, None, apple, None, None), [true, true]);
        assert_eq!(view(weapon, Some(12), apple, None, None), [true, false]);
        assert_eq!(view(apple, None, weapon, Some(12), None), [false, true]);
    }
    assert_eq!(view(charged, None, apple, None, None), [true, false]);
    assert_eq!(view(apple, None, charged, None, None), [true, true]);
    assert_eq!(view(apple, None, charged, None, Some(false)), [true, false]);
    assert_eq!(view(charged, None, apple, None, Some(true)), [true, true]);
}
