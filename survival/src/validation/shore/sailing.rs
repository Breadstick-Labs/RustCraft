use super::*;
use Block::*;

fn canal(floor: Block) -> (World, Life, Explorer, Player) {
    let mut w = World::new(95);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for x in -3..=25 {
        for z in 0..=6 {
            w.set(x, 94, z, floor);
            w.set(
                x,
                95,
                z,
                if x < 0 || z == 0 || z == 6 {
                    Stone
                } else {
                    Water
                },
            );
            for y in 96..101 {
                w.set(x, y, z, Air);
            }
        }
    }
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(333));
    let mut p = Player::new(w.seed());
    p.yaw = std::f32::consts::FRAC_PI_2;
    p.pitch = -1.72f32.atan2(2.);
    p.relocate([-1.5, 96., 3.5]);
    p.step(&mut w, Default::default(), false, 0.05);
    assert!(p.grounded());
    (w, l, a, p)
}

fn board(w: &mut World, l: &mut Life, a: &mut Explorer, p: &mut Player) {
    use_item(w, l, a, p, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    let seat = use_item(w, l, a, p, Some(Command::Use)).teleport.unwrap();
    assert!(matches!(a.mount, Some(Ride::Craft(_))));
    p.relocate(seat);
}

fn step(
    w: &mut World,
    l: &mut Life,
    a: &mut Explorer,
    p: &mut Player,
    drive: bool,
    c: Option<Command>,
) {
    l.control_carts(a, p, [0., if drive { 1. } else { 0. }]);
    l.tick_players(w, [(&*a, &*p)]);
    l.tick_actor(w, a, p.feet, drive);
    let out = use_item(w, l, a, p, c);
    p.relocate(out.teleport.unwrap());
    let v = l.fleet.views().next().unwrap();
    assert_eq!(Some(p.feet), v.seat(0));
    assert!(matches!(a.mount, Some(Ride::Craft(_))));
}

#[test]
fn moving_hulls_harvest_each_pad_once_and_keep_the_rider_clear() {
    let obstacle = [4, 96, 3];
    for floor in [Stone, SoulSand] {
        for kind in ["clear", "pad", "stone", "roof", "boat", "lava"] {
            for reload in [false, true] {
                let (mut w, mut l, mut a, mut p) = canal(floor);
                board(&mut w, &mut l, &mut a, &mut p);
                match kind {
                    "pad" => {
                        w.set(4, 96, 3, LilyPad);
                    }
                    "stone" => {
                        w.set(4, 96, 3, Stone);
                    }
                    "roof" => {
                        w.set(4, 98, 3, Stone);
                    }
                    "boat" => {
                        l.fleet
                            .launch(&mut w, VehicleKind::Boat, [4, 95, 3], [1., 0., 0.])
                            .unwrap();
                    }
                    "lava" => {
                        w.set(4, 96, 3, Lava);
                    }
                    _ => {}
                }
                let start = p.feet;
                for _ in 0..12 {
                    step(
                        &mut w,
                        &mut l,
                        &mut a,
                        &mut p,
                        false,
                        Some(Command::RepeatUse),
                    );
                    assert_eq!(p.feet, start);
                }
                let mut seen = 0;
                for t in 1..=60 {
                    step(&mut w, &mut l, &mut a, &mut p, true, None);
                    seen += usize::from(l.take_changes().contains(&obstacle));
                    if reload && matches!(t, 12 | 24) {
                        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                        a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
                    }
                }
                let pass = matches!(kind, "clear" | "pad");
                let x = l.fleet.views().next().unwrap().at[0];
                if pass {
                    assert!(x > 16.);
                } else {
                    // A stopped hull must keep its bow clear of the near
                    // face of a block or the other hull's occupied width.
                    let face = if kind == "boat" { 4.5 - 0.43 } else { 4. };
                    assert!(x > 3. && x + 0.43 <= face, "{kind} {x}");
                }
                let pads = count(&a, 111) + loose(&l, 111);
                assert_eq!(pads, usize::from(kind == "pad"));
                assert_eq!(seen, pads);
                // Raw canal edits start as still water. Harvesting a pad sends
                // the neighbor update that starts a current above soul sand.
                let expected = if floor == SoulSand && kind == "pad" {
                    BubbleColumn
                } else {
                    Water
                };
                assert_eq!(
                    w.get(4, 95, 3),
                    expected,
                    "{floor:?} {kind} reload={reload}"
                );
                assert_eq!(a.vitals.health, 20);
                assert_eq!(l.fleet.views().count(), 1 + usize::from(kind == "boat"));
                record(
                    "boat_lane",
                    format!("{floor:?}/{kind}/{reload}"),
                    json!({
                        "rest":12,"ticks":60,"x":x,"mounted":a.mount.is_some(),"pads":pads,"edits":seen,"health":a.vitals.health,
                    }),
                );
            }
        }
    }
}

#[test]
fn a_blocked_launch_or_seat_never_spends_the_boat_or_issues_a_ticket() {
    for (y, block) in [
        (96, Stone),
        (96, LilyPad),
        (97, Stone),
        (98, Slab),
        (97, Lava),
        (96, Fire),
    ] {
        let (mut w, mut l, mut a, p) = canal(Stone);
        w.set(0, y, 3, block);
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(333)));
        assert!(l.fleet.views().next().is_none());
        assert!(!a.journal.used.contains_key(&333));
        assert_eq!(w.get(0, y, 3), block);
        w.set(0, y, 3, Air);
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        assert_eq!(l.fleet.views().count(), 1);
        assert_eq!(a.journal.used.get(&333), Some(&1));
        w.set(0, y, 3, block);
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        assert!(a.mount.is_none());
    }
}

#[test]
fn a_meal_and_fresh_use_keep_the_seat_until_explicit_dismount() {
    for shore in [true, false] {
        let (mut w, mut l, mut a, mut p) = canal(Stone);
        board(&mut w, &mut l, &mut a, &mut p);
        let initial = p.feet;
        let Some(Ride::Craft(ticket)) = a.mount else {
            unreachable!()
        };
        a.pack.items.belt[0] = Some(Stack::one(297));
        a.vitals.food = 10;
        step(&mut w, &mut l, &mut a, &mut p, false, Some(Command::Eat));
        for _ in 0..32 {
            step(&mut w, &mut l, &mut a, &mut p, false, None);
        }
        assert!(a.vitals.food > 10);
        assert_eq!(p.feet, initial);
        assert_eq!(l.fleet.rider_kind(ticket), Some(VehicleKind::Boat));
        a.pack.items.belt[0] = Some(Stack::one(373));
        if !shore {
            w.set(-1, 97, 3, Stone);
        }
        let follow = use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        assert_eq!(follow.teleport, Some(initial));
        assert!(matches!(a.mount, Some(Ride::Craft(t)) if t == ticket));
        let out = use_item(&mut w, &mut l, &mut a, &p, Some(Command::Dismount));
        assert_eq!(
            out.teleport,
            Some(if shore {
                [-0.5, 96., 3.5]
            } else {
                [0.5, initial[1], 3.5]
            })
        );
        assert!(a.mount.is_none());
        assert_eq!(l.fleet.rider_kind(ticket), None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(373)));
    }
}

#[test]
fn an_old_submerged_launch_returns_to_the_exposed_surface() {
    let (mut w, mut l, _, p) = canal(Stone);
    l.fleet
        .launch(&mut w, VehicleKind::Boat, [0, 95, 3], [1., 0., 0.])
        .unwrap();
    for y in 92..95 {
        w.set(0, y, 3, Water);
    }
    let mut saved = serde_json::to_value(&l.fleet).unwrap();
    saved["crafts"][0]["view"]["at"][1] = json!(92.96);
    l.fleet = serde_json::from_value(saved).unwrap();
    l.tick(&mut w, &[p.feet]);
    let at = l.fleet.views().next().unwrap().at;
    assert!(at[1] > 95.8 && at[1] < 96.);
}

#[test]
fn a_wall_or_the_reach_limit_prevents_boarding_and_launching() {
    let (mut w, mut l, mut a, mut p) = canal(Stone);
    p.relocate([-5.5, 96., 3.5]);
    p.pitch = -1.72f32.atan2(6.);
    use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
    assert!(l.fleet.views().next().is_none());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(333)));
    p.relocate([-1.5, 96., 3.5]);
    p.pitch = -1.72f32.atan2(2.);
    w.set(-1, 96, 3, Glass);
    use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
    assert!(l.fleet.views().next().is_none());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(333)));
    l.fleet
        .launch(&mut w, VehicleKind::Boat, [0, 95, 3], [1., 0., 0.])
        .unwrap();
    use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
    assert!(a.mount.is_none());
    assert_eq!(l.fleet.views().count(), 1);
    w.set(-1, 96, 3, Air);
    use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
    assert!(a.mount.is_some());
}

#[test]
fn a_full_fleet_refuses_another_launch_without_billing_the_player() {
    let (mut w, mut l, mut a, p) = canal(Stone);
    for x in 0..32 {
        for z in 0..32 {
            w.set(x, 112, z, Rail);
            l.fleet
                .launch(&mut w, VehicleKind::Cart, [x, 112, z], [1., 0., 0.])
                .unwrap();
        }
    }
    use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(333)));
    assert_eq!(l.fleet.views().count(), 1024);
}

#[test]
fn chest_boats_launch_board_and_retain_cargo_through_reload() {
    for id in 621..=631 {
        let (mut w, mut l, mut a, mut p) = canal(Stone);
        a.pack.items.belt[0] = Some(Stack::one(id));
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        let v = l.fleet.views().next().expect("placed chest boat");
        assert_eq!(v.kind.item(), id);
        p.sneaking = true;
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        assert_eq!(l.viewer_storage(&a).unwrap().len(), 27);
        assert_eq!(
            l.open_chest(&a),
            Some(crate::life::OpenChest::Vehicle(v.id))
        );
        a.pack.cursor = Some(Stack::one(264));
        use_item(
            &mut w,
            &mut l,
            &mut a,
            &p,
            Some(Command::Click(crate::Slot::Chest(26), false)),
        );
        assert!(a.pack.cursor.is_none());
        l.close(&mut a, p.feet);
        assert_eq!(l.open_chest(&a), None);
        p.sneaking = false;
        let seat = use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use))
            .teleport
            .unwrap();
        p.relocate(seat);
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Inventory));
        assert_eq!(
            l.open_chest(&a),
            Some(crate::life::OpenChest::Vehicle(v.id))
        );
        assert_eq!(l.viewer_storage(&a).unwrap()[26], Some(Stack::one(264)));
        use_item(&mut w, &mut l, &mut a, &p, Some(Command::Close));
        assert!(a.mount.is_some());
        assert_eq!(l.open_chest(&a), None);
        let mut restored: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(
            restored.fleet.break_vehicle(v.id),
            vec![(264, 0, 1), (id, 0, 1)]
        );
    }
}

#[test]
fn every_packaged_hull_fuels_six_smelts_and_round_trips_as_one_item() {
    for id in std::iter::once(333).chain(621..=641) {
        let hull = Stack::one(id);
        assert!(hull.valid());
        let saved = serde_json::to_vec(&hull).unwrap();
        let restored: Stack = serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored, hull);
        assert_eq!(restored.fuel_ticks(), 1200, "hull {id}");
    }
}
