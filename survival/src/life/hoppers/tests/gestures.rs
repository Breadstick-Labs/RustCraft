use super::*;

fn aim(target: Cell, adjacent: Cell) -> Aim {
    Aim {
        feet: [-0.5, 110., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((target, adjacent)),
        can_place: true,
    }
}

fn click(l: &mut Life, w: &mut World, a: &mut Explorer, c: Command) {
    l.act(w, a, aim(P, DOWN), false, Some(c));
}

#[test]
fn sneak_aims_at_the_clicked_inventory_and_an_underside_defaults_down() {
    for face in [
        [0, -1, 0],
        [0, 1, 0],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
    ] {
        let mut l = Life::default();
        let mut w = World::new(79);
        let mut a = Explorer::default();
        let mut player = Player::new(79);
        player.feet = aim(P, DOWN).feet;
        let q = offset(P, face);
        put(&mut l, &mut w, q, Block::Chest);
        a.pack.items.belt[0] = stack(210, 2);
        let use_once = |l: &mut Life, w: &mut World, a: &mut Explorer, player: &Player| {
            l.act_from(w, a, aim(q, P), false, Some(Command::Use), Some(player))
        };
        assert!(use_once(&mut l, &mut w, &mut a, &player).changed.is_none());
        assert_eq!(a.station, Station::Chest(q));
        assert_eq!(a.pack.items.belt[0], stack(210, 2));
        click(&mut l, &mut w, &mut a, Command::Close);
        player.sneaking = true;
        assert_eq!(use_once(&mut l, &mut w, &mut a, &player).changed, Some(P));
        assert_eq!(a.station, Station::Closed);
        assert_eq!(a.pack.items.belt[0], stack(210, 1));
        assert_eq!(at(&mut w, P), Block::hopper(face, true));
        put(&mut l, &mut w, q, Block::Air);
        assert_eq!(at(&mut w, P), Block::hopper(face, true));
        assert_eq!(crate::placement::pick(at(&mut w, P)), stack(210, 1));
    }
}

#[test]
fn host_binds_five_slots_rejects_out_of_range_and_closes_both_sessions_on_replacement() {
    let (mut l, mut w) = scene();
    let (mut a, mut b) = (Explorer::default(), Explorer::default());
    a.pack.items.belt[0] = stack(4, 16);
    for user in [&mut a, &mut b] {
        click(&mut l, &mut w, user, Command::Use);
        assert_eq!(user.station, Station::Hopper(P));
        assert_eq!(l.storage_view(&user.station).unwrap().len(), 5);
    }
    for i in [5, 6, 27, 53, 255] {
        click(
            &mut l,
            &mut w,
            &mut a,
            Command::MoveStack(Slot::Belt(0), Slot::Chest(i)),
        );
        assert_eq!(a.pack.items.belt[0], stack(4, 16));
    }
    click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(0)));
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 16));
    click(&mut l, &mut w, &mut b, Command::Click(Slot::Chest(0), true));
    assert_eq!(b.pack.cursor, stack(4, 8));
    let mut sweep = Spread::default();
    for i in 1..5 {
        assert!(sweep.visit(Slot::Chest(i), b.pack.cursor.unwrap(), None));
    }
    click(&mut l, &mut w, &mut b, Command::Spread(sweep));
    assert_eq!(l.hopper(P).unwrap()[1..], [stack(4, 1); 4]);
    assert_eq!(b.pack.cursor, stack(4, 4));
    click(&mut l, &mut w, &mut a, Command::SwapBelt(Slot::Chest(1), 3));
    assert_eq!(a.pack.items.belt[3], stack(4, 1));
    put(&mut l, &mut w, P, Block::Air);
    put(&mut l, &mut w, P, Block::HopperWest);
    slots(&mut l, P)[0] = stack(265, 3);
    for user in [&mut a, &mut b] {
        click(&mut l, &mut w, user, Command::QuickMove(Slot::Chest(0)));
        assert_eq!(user.station, Station::Closed);
        assert!(user.pack.cursor.is_none());
    }
    assert_eq!(l.hopper(P).unwrap()[0], stack(265, 3));
    assert_eq!(b.pack.items.belt[0], stack(4, 4));
    assert_eq!(
        l.entities
            .iter()
            .filter_map(|e| if let Body::Drop(s) = e.body {
                Some(s.count)
            } else {
                None
            })
            .sum::<u8>(),
        11
    );
}

#[test]
fn every_count_has_a_normalized_signal_and_manual_deposits_do_not_force_a_delay() {
    let (mut l, mut w) = scene();
    for count in 0..=320u16 {
        for (i, slot) in slots(&mut l, P).iter_mut().enumerate() {
            let n = count.saturating_sub(i as u16 * 64).min(64) as u8;
            *slot = if n == 0 { None } else { stack(1, n) };
        }
        assert_eq!(
            l.hopper_signal(P),
            Some(if count == 0 {
                0
            } else {
                1 + (count * 14 / 320) as u8
            })
        );
    }
    slots(&mut l, P).fill(stack(257, 1));
    assert_eq!(l.hopper_signal(P), Some(15));
    slots(&mut l, P).fill(None);
    put(&mut l, &mut w, DOWN, Block::Chest);
    let mut a = Explorer::default();
    a.pack.items.belt[0] = stack(210, 1);
    click(&mut l, &mut w, &mut a, Command::Use);
    click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(0)));
    assert_eq!(delay(&l, P), 0);
    l.tick(&mut w, &[]);
    assert_eq!(l.chest(DOWN).unwrap()[0], stack(210, 1));
}

#[test]
fn tool_gates_only_the_hopper_and_delivers_all_five_stacks_once_after_reloads() {
    for (id, ticks) in [
        (0, 300),
        (270, 45),
        (274, 23),
        (257, 15),
        (278, 12),
        (285, 8),
    ] {
        let result = crate::harvest(210, id, false, true).unwrap();
        assert_eq!(result.ticks, ticks, "tool {id}");
        assert_eq!(result.drop, (id != 0).then_some(Stack::one(210)));
    }
    for (mode, held, product) in [
        (Mode::Survival, None, 0),
        (Mode::Survival, stack(278, 1), 1),
        (Mode::Creative, None, 0),
    ] {
        let (mut l, mut w) = scene();
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        a.pack.items.belt[0] = held;
        slots(&mut l, P).fill(stack(4, 64));
        for _ in 0..301 {
            if l.act(&mut w, &mut a, aim(P, DOWN), true, None).changed == Some(P) {
                break;
            }
        }
        assert_eq!(at(&mut w, P), Block::Air);
        for _ in 0..2 {
            reload(&mut l, &mut w);
            l.reconcile_cell(&mut w, P);
            assert!(l.hopper(P).is_none());
            let count = |id| {
                l.entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if s.id == id => Some(u16::from(s.count)),
                        _ => None,
                    })
                    .sum::<u16>()
            };
            assert_eq!(count(4), 320);
            assert_eq!(count(210), product);
        }
    }
}
