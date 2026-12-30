//! Exercise the real compact wire adapter independently of rendering.
use rustcraft_survival::life::{ActorView, ArmorMaterial, Body, Creature, Form, MobSignal};

fn wire(e: &ActorView) -> Vec<u8> {
    postcard::to_allocvec(e).unwrap()
}

fn round_trip(view: &ActorView) {
    let data = wire(view);
    let (other, rest) = postcard::take_from_bytes::<ActorView>(&data).unwrap();
    assert!(rest.is_empty());
    assert_eq!(wire(&other), data);
    assert_eq!(
        serde_json::to_value(view).unwrap(),
        serde_json::to_value(&other).unwrap()
    );
}

#[test]
fn live_actors_have_physical_limits_even_if_the_studio_can_stage_a_pose() {
    use Creature::*;
    use rustcraft_survival::life::{MobKit, Weapon};
    let mut view = ActorView::staged(77, [1., 2., 3.], Body::Creature(Pig), Form::Natural);
    let live = |e: &ActorView| {
        let observed: ActorView = postcard::from_bytes(&wire(e)).unwrap();
        observed.valid_for_play()
    };
    assert!(live(&view));
    view.kit = MobKit::default().with_weapon(Weapon::Bow);
    assert!(view.valid_pose());
    assert!(!live(&view));
    view.kit = MobKit::default();
    view.health = 11;
    assert!(!live(&view));
    view.body = Body::Young(LanternMoth);
    view.health = 6;
    assert!(!live(&view));
    view.body = Body::Creature(LanternMoth);
    assert!(live(&view));
    view.body = Body::Young(Wolf);
    view.health = 40;
    assert!(!live(&view));
    view = view.with_companion_pose(true, false);
    assert!(live(&view));
    view.health += 1;
    assert!(!live(&view));
    view = view.with_companion_pose(false, false);
    view.body = Body::Creature(Frostbite);
    view.kit = MobKit::default()
        .with_weapon(Weapon::Trident)
        .with_shell(true);
    view.health = Frostbite.species().health * 5;
    assert!(live(&view));
    view.health += 1;
    assert!(!live(&view));
}

#[test]
fn the_default_body_needs_no_extra_bytes_for_a_pose_or_absent_equipment() {
    let mut idle = ActorView::staged(
        13,
        [1., 2., -3.],
        Body::Creature(Creature::Sheep),
        Form::Natural,
    );
    let plain = wire(&idle);
    let body = postcard::to_allocvec(&(idle.id, idle.at, idle.body, idle.health)).unwrap();
    assert_eq!(&plain[1..], body);
    assert_eq!(plain[0], 1);
    round_trip(&idle);
    idle.form = Form::Wool {
        dye: 7,
        shorn: true,
    };
    round_trip(&idle);
    let decorated = wire(&idle);
    assert_eq!(decorated[0], 2);
    for end in 0..decorated.len() {
        assert!(postcard::from_bytes::<ActorView>(&decorated[..end]).is_err());
    }
    let mut duplicate = decorated.clone();
    duplicate[0] += 1;
    duplicate.extend_from_slice(&decorated[plain.len()..]);
    assert!(postcard::from_bytes::<ActorView>(&duplicate).is_err());
    let mut unknown = decorated;
    unknown[plain.len()] = 126;
    assert!(postcard::from_bytes::<ActorView>(&unknown).is_err());
}

#[test]
fn adjacent_views_keep_full_ids_and_do_not_inherit_their_neighbors_gear_or_motion() {
    let mut wolf = ActorView::staged(
        u64::MAX - 16,
        [0.; 3],
        Body::Young(Creature::Wolf),
        Form::breed(Creature::Wolf, 8, 6),
    )
    .with_mob_pose(MobSignal::Rest, 1.8, -0.4, true)
    .with_companion_pose(true, true);
    wolf.kit = wolf.kit.with_armor(2, ArmorMaterial::Diamond);
    let mut pig = ActorView::staged(2, [1.; 3], Body::Creature(Creature::Pig), Form::Natural);
    pig.set_saddled(true);
    let bare = ActorView::staged(3, [2.; 3], Body::Creature(Creature::Pig), Form::Natural);
    let mut creeper =
        ActorView::staged(4, [3.; 3], Body::Creature(Creature::Creeper), Form::Natural)
            .with_mob_pose(MobSignal::Fuse(29), 0.3, 0.1, false);
    creeper.set_powered(true);
    let group = [wolf, pig, bare, creeper];
    let packet = postcard::to_allocvec(&group).unwrap();
    let (after, rest) = postcard::take_from_bytes::<[ActorView; 4]>(&packet).unwrap();
    assert!(rest.is_empty());
    assert_eq!(
        serde_json::to_value(&group).unwrap(),
        serde_json::to_value(&after).unwrap()
    );
    assert!(after[0].bonded() && after[0].seated());
    assert!(after[1].saddled() && !after[2].saddled());
    assert!(after[3].powered());
    assert_eq!(after[3].mob_signal(), MobSignal::Fuse(29));
}

#[test]
fn display_equipment_round_trips_and_rejects_invalid_slot_assignments() {
    use rustcraft_survival::life::form::DisplayPose;
    use serde_json::json;
    for kind in [Creature::Mannequin, Creature::ArmorStand] {
        let mut actor = ActorView::staged(
            16,
            [1.5, 90., 2.5],
            Body::Creature(kind),
            Form::Display {
                pose: DisplayPose::Waving,
                yaw: 128,
            },
        )
        .with_mob_pose(MobSignal::Rest, std::f32::consts::PI, 0., false);
        actor.health = kind.species().health;
        let mut data = serde_json::to_value(actor).unwrap();
        data["pose"]["detail"] = json!({"Display": {
            "armor": [310,311,312,313], "hands": [[280,0],[35,4]]
        }});
        let dressed: ActorView = serde_json::from_value(data.clone()).unwrap();
        assert!(dressed.valid_for_play());
        round_trip(&dressed);
        let gear = dressed.display_gear().unwrap();
        assert_eq!(gear.hand(0).unwrap().id, 280);
        assert_eq!(gear.hand(1).unwrap().meta, 4);
        for (slot, value) in [
            ("armor", json!([313, 311, 312, 310])),
            ("hands", json!([[310, 0], null])),
            ("hands", json!([[35, 999], null])),
        ] {
            let mut wrong = data.clone();
            wrong["pose"]["detail"]["Display"][slot] = value;
            let wrong: ActorView = serde_json::from_value(wrong).unwrap();
            let received: ActorView = postcard::from_bytes(&wire(&wrong)).unwrap();
            assert!(!received.valid_for_play());
        }
    }
}

#[test]
fn ominous_warnings_and_moving_cages_keep_only_valid_public_payloads() {
    use rustcraft_survival::life::OminousLoad;
    use rustcraft_voxel::vehicles::VehicleKind;
    let warning = |age, delay| Body::OminousItem {
        load: OminousLoad::Poison,
        age,
        delay,
    };
    let cart = |egg| Body::Vehicle(VehicleKind::SpawnerCart { egg }, 0.);
    for (body, allowed) in [
        (warning(0, 60), true),
        (warning(119, 120), true),
        (warning(60, 60), false),
        (warning(0, 121), false),
        (cart(None), true),
        (cart(Some(172)), true),
        (cart(Some(u16::MAX)), false),
    ] {
        let mut view = ActorView::staged(12, [0., 116., 0.], body, Form::Natural);
        view.health = 1;
        round_trip(&view);
        let remote: ActorView = postcard::from_bytes(&wire(&view)).unwrap();
        assert_eq!(remote.valid_for_play(), allowed);
    }
}
