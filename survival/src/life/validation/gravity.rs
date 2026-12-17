//! Account for each loose block as terrain, a descending body or an item.
use super::*;
use Block::*;

const LOOSE: [Block; 3] = [Sand, Gravel, DragonEgg];

fn shaft(y: i32, b: Block) -> (World, Life, Point) {
    let mut w = World::new(77);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for x in 13..=17 {
        for z in 14..=16 {
            w.set(x, y - 1, z, Stone);
            for h in y..=y + 4 {
                w.set(x, h, z, Air);
            }
        }
    }
    assert!(l.change(&mut w, [15, y + 4, 15], b));
    (w, l, [13.5, y as f32, 16.5])
}

fn resume(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = reload(l);
}

fn check_unit(w: &mut World, l: &Life, y: i32, b: Block) -> bool {
    let mut count = 0;
    for x in [15, 16] {
        for h in y - 1..=y + 4 {
            count += usize::from(w.get(x, h, 15) == b);
        }
    }
    for e in &l.entities {
        if let Body::Drop(s) = e.body {
            assert_eq!(s, Stack::one(b.launch_id()));
            assert!(!at(w, cell(e.at)).is_solid());
            count += 1;
        }
    }
    let moving = l
        .environment
        .falling_blocks()
        .filter(|(_, stack, _)| stack.id == b.launch_id())
        .count();
    assert_eq!(count + moving, 1, "{b:?} on tick {}", l.time);
    moving == 1
}

#[test]
fn recovery_stops_at_walls_and_only_climbs_the_loose_column() {
    let mut w = World::new(77);
    let l = Life::default();
    let mut visitor = Player::new(77);
    visitor.relocate([15.5, 111., 15.5]);
    for x in 14..=16 {
        for z in 14..=16 {
            for y in 110..=116 {
                w.set(
                    x,
                    y,
                    z,
                    if x == 15 && z == 15 && y >= 111 {
                        Air
                    } else {
                        Bedrock
                    },
                );
            }
        }
    }
    w.set(15, 111, 15, Stone);
    assert!(!l.recover_player(&mut w, &mut visitor));
    w.set(15, 111, 15, Sand);
    w.set(15, 112, 15, Gravel);
    w.set(15, 113, 15, Bedrock);
    assert!(!l.recover_player(&mut w, &mut visitor));
    assert_eq!(visitor.feet, [15.5, 111., 15.5]);
    w.set(15, 113, 15, DragonEgg);
    assert!(l.recover_player(&mut w, &mut visitor));
    assert_eq!(visitor.feet, [15.5, 114., 15.5]);
    assert!(!l.recover_player(&mut w, &mut visitor));
    assert_eq!([111, 112, 113].map(|y| w.get(15, y, 15)), LOOSE);
}

#[test]
fn only_the_body_at_impact_prevents_a_solid_landing() {
    for b in LOOSE {
        for y in [1, HEIGHT as i32 - 5] {
            let h = y as f32;
            for (case, feet, blocked) in [
                ("feet", [15.5, h, 15.5], true),
                ("head", [15.5, h, 15.5], true),
                ("edge", [16.27, h, 15.5], true),
                ("corner", [16.27, h, 16.27], true),
                ("tangent", [16.29, h, 15.5], false),
                ("above", [15.5, h + 1., 15.5], false),
                ("departed", [15.5, h, 15.5], false),
            ] {
                let (mut w, mut l, observer) = shaft(y, b);
                let mut visitor = Player::new(77);
                let head = case == "head";
                let impact = if head { 14 } else { 16 };
                for t in 1..=20 {
                    if head && t == 6 {
                        // Dust supports the block without supporting a player.
                        assert!(l.change(&mut w, [15, y, 15], RedstoneWire));
                    }
                    visitor.feet = if t < 6 || (case == "departed" && t >= impact) {
                        observer
                    } else {
                        feet
                    };
                    l.tick(&mut w, &[observer, visitor.feet]);
                    l.take_changes();
                    if t == impact - 1 || t == impact {
                        resume(&mut w, &mut l);
                    }
                    assert_eq!(check_unit(&mut w, &l, y, b), (2..impact).contains(&t));
                    assert!(!visitor.obstructed_by_edit(&w), "{case} tick {t}");
                }
                let at = w.get(15, y + i32::from(head), 15);
                assert_eq!(at, if blocked { Air } else { b });
                let stacks = drops(&l);
                assert_eq!(stacks.len(), usize::from(blocked));
                record(
                    "gravity_visit",
                    format!("{b:?}/{y}/{case}"),
                    json!({
                        "material":b.launch_id(),"impact":impact,"terrain":at.launch_id(),"drops":stacks
                    }),
                );
            }
        }
    }
}

#[test]
fn edits_and_strokes_between_release_and_landing_keep_one_unit_and_their_contents() {
    let y = HEIGHT as i32 - 5;
    let p = [15, y, 15];
    let lever = [13, y, 15];
    let gems = Stack {
        id: 264,
        meta: 0,
        count: 7,
    };
    for b in LOOSE {
        for (case, finish) in [
            ("torch", 14),
            ("chest", 14),
            ("filled", 15),
            ("ceiling", 3),
            ("shift", if b == DragonEgg { 17 } else { 25 }),
            ("retract", 25),
        ] {
            let (mut w, mut l, observer) = shaft(y, b);
            if matches!(case, "shift" | "retract") {
                for (at, block) in [(lever, Lever), ([14, y, 15], Piston)] {
                    assert!(l.change(&mut w, at, block));
                    l.machines.edit(&mut w, at, [1., 0., 0.], [0, -1, 0]);
                }
                w.set(16, y - 1, 15, Air);
                w.set(16, y - 2, 15, Stone);
            }
            let mut last = 0;
            let mut drop_at = None;
            for tick in 1..=30 {
                match (case, tick) {
                    ("torch", 6) => assert!(l.change(&mut w, p, Torch)),
                    ("chest", 6) => {
                        assert!(l.change(&mut w, p, Chest));
                        assert!(l.open_storage(&mut w, p));
                        *l.storage_slot(p, 4).unwrap() = Some(gems);
                    }
                    ("filled", 15) | ("ceiling", 3) => {
                        let start = if case == "filled" { y } else { y + 3 };
                        for h in start..=start + 1 {
                            assert!(l.change(&mut w, [15, h, 15], Stone));
                        }
                    }
                    ("shift", 17) | ("retract", 6 | 17) => {
                        assert!(l.machines.interact(&mut w, lever, l.time))
                    }
                    _ => {}
                }
                l.tick(&mut w, &[observer]);
                // Checkpoint before any renderer or host drains the writes.
                if tick == 2 || tick == 6 || tick == 17 || tick == finish {
                    resume(&mut w, &mut l);
                }
                l.take_changes();
                if !drops(&l).is_empty() {
                    drop_at.get_or_insert(tick);
                }
                if check_unit(&mut w, &l, y, b) {
                    last = tick;
                }
            }
            let settled = drop_at.unwrap_or(last + 1);
            assert_eq!(settled, finish, "{b:?}/{case}");
            let base = at(&mut w, p);
            match case {
                "torch" => assert_eq!(base, Torch),
                "chest" => {
                    assert_eq!(base, Chest);
                    assert_eq!(w.get(15, y + 1, 15), b);
                    assert!(!l.open_storage(&mut w, p));
                    assert_eq!(l.chest(p).unwrap()[4], Some(gems));
                }
                "filled" => assert_eq!([base, w.get(15, y + 1, 15)], [Stone; 2]),
                "ceiling" => assert_eq!([w.get(15, y + 3, 15), w.get(15, y + 4, 15)], [Stone; 2]),
                "shift" => assert_eq!(
                    [base, w.get(16, y - 1, 15)],
                    [PistonHeadEast, if b == DragonEgg { Air } else { b }]
                ),
                "retract" => assert_eq!(base, b),
                _ => unreachable!(),
            }
            let stacks = drops(&l);
            assert_eq!(
                stacks.len(),
                usize::from(
                    matches!(case, "torch" | "filled" | "ceiling")
                        || (b == DragonEgg && case == "shift")
                )
            );
            record(
                "gravity_edit",
                format!("{b:?}/{case}"),
                json!({
                    "material":b.launch_id(),"finish":settled,"terrain":base.launch_id(),"drops":stacks,
                    "stored":l.chest(p).and_then(|c| c[4])
                }),
            );
        }
    }
}
