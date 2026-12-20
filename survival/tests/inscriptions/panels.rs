use super::*;
use rustcraft_survival::life::{Aim, Command, Explorer, Life, Station};
use rustcraft_voxel::{
    World,
    signs::{Board, Mount},
};

const P: [i32; 3] = [-16, 115, 16];

fn aim(side: f32) -> Aim {
    Aim {
        feet: [-15.5, 115., 16.5 + 3. * side],
        direction: [0., 0., -side],
        slot: 0,
        hit: Some((P, [P[0], P[1], P[2] + side as i32])),
        can_place: true,
    }
}
fn edit(row: u8, expected: char, ch: char) -> Command {
    edit_columns(row, expected, ch, 15)
}
fn edit_columns(row: u8, expected: char, ch: char, count: usize) -> Command {
    let pad = |c| std::array::from_fn(|i| if i < count { c } else { '\0' });
    Command::EditSign {
        row,
        expected: pad(expected),
        text: pad(ch),
    }
}
fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}
#[test]
fn only_post_ceiling_and_side_beam_boards_have_a_reverse() {
    for mount in [
        Mount::Post,
        Mount::Wall,
        Mount::Parallel,
        Mount::Converging,
        Mount::Bracket,
    ] {
        let mut l = Life::default();
        let mut w = World::new(22);
        let mut first = Explorer::default();
        let mut second = Explorer::default();
        let mut rival = Explorer::default();
        first.owner = 1;
        second.owner = 2;
        rival.owner = 3;
        let board = Board {
            kind: 9,
            mount,
            rotation: if mount == Mount::Bracket { 12 } else { 0 },
            wet: true,
        };
        assert!(l.change(&mut w, P, board.block().unwrap()));
        let two = mount != Mount::Wall;
        let count = if mount.hanging() { 10 } else { 15 };
        let edit = |row, expected, ch| edit_columns(row, expected, ch, count);
        for (which, side) in [(&mut first, 1.), (&mut second, -1.), (&mut rival, -1.)] {
            l.act(&mut w, which, aim(side), false, Some(Command::Use));
            assert_eq!(which.station, Station::Sign(P));
            assert_eq!(which.editing_back(), two && side < 0.);
        }
        l.act(&mut w, &mut first, aim(1.), false, Some(edit(1, '\0', 'F')));
        l.act(
            &mut w,
            &mut second,
            aim(-1.),
            false,
            Some(edit(1, '\0', 'B')),
        );
        l.act(
            &mut w,
            &mut rival,
            aim(-1.),
            false,
            Some(edit(1, '\0', 'C')),
        );
        if two {
            // Seeing the correct snapshot does not let a back editor
            // redirect a packet through the front of the same sign.
            l.act(&mut w, &mut second, aim(1.), false, Some(edit(1, 'B', 'D')));
        }
        let saved = reload(&l);
        for marks in [
            &l.furnishings,
            &saved.furnishings,
            &l.furnishings.view(aim(1.).feet),
        ] {
            assert_eq!(marks.signs[&P][1], "F".repeat(count));
            let back = marks.signs.face(&P, true);
            if two {
                assert_eq!(back.unwrap()[1], "B".repeat(count));
            } else {
                assert!(back.is_none());
            }
        }
        let mut restored: Explorer =
            serde_json::from_slice(&serde_json::to_vec(&second).unwrap()).unwrap();
        assert!(!restored.editing_back());
        l.act(
            &mut w,
            &mut restored,
            aim(-1.),
            false,
            Some(edit(1, 'B', 'R')),
        );
        assert_eq!(restored.station, Station::Closed);
        let replacement = Board { kind: 10, ..board }.block().unwrap();
        assert!(l.change(&mut w, P, replacement));
        l.act(&mut w, &mut first, aim(1.), false, Some(edit(0, '\0', 'R')));
        l.act(
            &mut w,
            &mut second,
            aim(-1.),
            false,
            Some(edit(0, '\0', 'R')),
        );
        assert!(l.furnishings.signs.is_empty());
        assert!(l.furnishings.signs.face(&P, true).is_none());
        assert_eq!(first.station, Station::Closed);
        assert_eq!(second.station, Station::Closed);
    }
}
#[test]
fn blank_backs_keep_the_original_save_shape_and_bad_sides_are_rejected() {
    let mut l = Life::default();
    let mut w = World::new(2);
    let mut writer = Explorer::default();
    l.change(&mut w, P, Block::StandingSign);
    assert!(l.furnishings.set_sign(&mut w, P, 1, b"Shore"));
    let plain = serde_json::json!([[P, ["", "Shore", "", ""]]]);
    assert_eq!(
        serde_json::to_value(&l).unwrap()["furnishings"]["signs"],
        plain
    );
    l = reload(&l);
    l.act(&mut w, &mut writer, aim(-1.), false, Some(Command::Use));
    l.act(
        &mut w,
        &mut writer,
        aim(-1.),
        false,
        Some(edit(0, '\0', '水')),
    );
    let mut extended = serde_json::to_value(&l).unwrap();
    assert!(
        serde_json::from_value::<Vec<([i32; 3], [String; 4])>>(
            extended["furnishings"]["signs"].clone()
        )
        .is_err()
    );
    for bad in ["\t", "1234567890123456", ""] {
        extended["furnishings"]["signs"][0][1]["back"][0] = serde_json::json!(bad);
        assert!(serde_json::from_value::<Life>(extended.clone()).is_err());
    }
    l.act(
        &mut w,
        &mut writer,
        aim(-1.),
        false,
        Some(edit(0, '水', '\0')),
    );
    assert_eq!(
        serde_json::to_value(&l).unwrap()["furnishings"]["signs"],
        plain
    );
    let mut old = Explorer::default();
    old.item_set = ItemSet::Switches;
    l.act(&mut w, &mut old, aim(-1.), false, Some(Command::Use));
    assert_eq!(old.station, Station::Closed);
    l.act(&mut w, &mut old, aim(1.), false, Some(Command::Use));
    assert_eq!(old.station, Station::Sign(P));
}
#[test]
fn nearby_selection_uses_one_shared_limit_for_both_surfaces() {
    let mut l = Life::default();
    let mut w = World::new(19);
    let mut a = Explorer::default();
    let mut total = 0;
    for x in -9..=9 {
        for z in -9..=9 {
            let p = [x, 115, z];
            let aim = Aim {
                feet: [x as f32 + 0.5, 115., z as f32 - 2.],
                hit: Some((p, [x, 115, z - 1])),
                ..aim(-1.)
            };
            l.change(&mut w, p, Block::StandingSign);
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            l.act(&mut w, &mut a, aim, false, Some(edit(0, '\0', 'B')));
            l.act(&mut w, &mut a, aim, false, Some(Command::Close));
            a.pack.items.belt[0] = Some(stack(351, 12));
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert!(a.pack.items.belt[0].is_none());
            total += 1;
        }
    }
    assert_eq!(l.furnishings.signs.len(), total);
    let visible = l.furnishings.view([0.5, 115., 0.5]);
    assert_eq!(visible.signs.len(), 256);
    for key in l.furnishings.signs.keys() {
        assert_eq!(
            visible.signs.dye(key, true),
            if visible.signs.contains_key(key) {
                12
            } else {
                0
            }
        );
        assert_eq!(
            visible.signs.contains_key(key),
            visible.signs.face(key, true).is_some()
        );
    }
    assert!(l.furnishings.view([98., 115., 0.5]).signs.is_empty());
}

#[test]
fn sparse_reverses_are_all_or_nothing_and_need_a_live_editor_for_the_back() {
    use rustcraft_survival::furnishings::Signs;
    let other = [P[0] + 1, P[1], P[2]];
    let outside = [P[0] + 2, P[1], P[2]];
    let mut signs = Signs::default();
    signs.insert(
        P,
        ["Front".into(), String::new(), String::new(), String::new()],
    );
    signs.insert(other, Default::default());
    let mut actor = Explorer::default();
    let row = |s: &str| [s.into(), String::new(), String::new(), String::new()];
    let good = (
        vec![(P, row("North")), (other, row("South"))],
        true,
        vec![(P, [1, 3])],
    );
    assert!(!actor.receive_inscriptions(&mut signs, good.clone()));
    assert!(signs.face(&P, true).is_none());
    actor.station = Station::Sign(P);
    assert!(actor.receive_inscriptions(&mut signs, good.clone()));
    assert!(actor.editing_back());
    assert_eq!(
        serde_json::to_value(signs.inscriptions(&actor)).unwrap(),
        serde_json::to_value(&good).unwrap()
    );
    for invalid in [
        vec![(P, row("A")), (P, row("B"))],
        vec![(other, row("A")), (P, row("B"))],
        vec![(P, row("A")), (outside, row("B"))],
        vec![(P, row("A")), (other, row(""))],
        vec![(other, row("a\nb"))],
        vec![(other, row("1234567890123456"))],
    ] {
        assert!(!actor.receive_inscriptions(&mut signs, (invalid, false, vec![])));
        assert!(actor.editing_back());
        assert_eq!(signs.face(&P, true).unwrap()[0], "North");
        assert_eq!(signs.face(&other, true).unwrap()[0], "South");
    }
    for invalid in [
        vec![(P, [1, 0]), (P, [2, 0])],
        vec![(other, [1, 0]), (P, [2, 0])],
        vec![(outside, [1, 0])],
        vec![(other, [0, 0])],
        vec![(other, [16, 0])],
        vec![(other, [0, 255])],
    ] {
        assert!(!actor.receive_inscriptions(&mut signs, (vec![], false, invalid)));
        assert!(actor.editing_back());
        assert_eq!(signs.dye(&P, false), 1);
        assert_eq!(signs.dye(&P, true), 3);
        assert_eq!(signs.face(&P, true).unwrap()[0], "North");
    }
    assert!(actor.receive_inscriptions(&mut signs, (vec![], false, vec![])));
    assert_eq!(signs.dye(&P, false), 0);
    assert_eq!(signs.dye(&P, true), 0);
    assert!(!actor.editing_back());
    assert!(signs.face(&P, true).is_none());
    assert_eq!(signs[&P][0], "Front");
}

#[test]
fn a_dense_room_keeps_the_editor_board_and_its_anchor_in_the_scene() {
    let mut marks = rustcraft_survival::furnishings::Furnishings::default();
    let p = [5, 115, 0];
    for x in -3..=3 {
        for y in 112..=118 {
            for z in -3..=3 {
                marks.signs.insert([x, y, z], Default::default());
            }
        }
    }
    marks.signs.insert(p, Default::default());
    marks.attachments.insert(p, [5, 114, 0]);
    let mut actor = Explorer::default();
    let feet = [0.5, 115., 0.5];
    assert!(!marks.view_for(feet, &actor).signs.contains_key(&p));
    actor.station = Station::Sign(p);
    let mut selected = marks.view_for(feet, &actor);
    assert_eq!(selected.signs.len(), 256);
    assert_eq!(selected.attachments[&p], [5, 114, 0]);
    assert!(selected.signs.contains_key(&p));
    assert!(!actor.receive_inscriptions(&mut marks.signs, (Vec::new(), false, vec![])));
    assert!(actor.receive_inscriptions(&mut selected.signs, (Vec::new(), true, vec![])));
    assert!(marks.view_for([90., 115., 0.], &actor).signs.is_empty());
}

#[test]
fn both_sign_faces_reject_a_wide_last_glyph_even_on_direct_commands() {
    use rustcraft_survival::furnishings::Signs;
    let mut l = Life::default();
    let mut w = World::new(9);
    let narrow = "ABCDEFGH..!!";
    let wide = "ABCDEFGH..!水";
    assert_eq!(Signs::columns(narrow), 40);
    assert_eq!(Signs::columns(wide), 42);
    for b in [Block::StandingSign, Block::OakHangingSign] {
        l.change(&mut w, P, b);
        let hanging = b.sign().unwrap().mount.hanging();
        for side in [-1., 1.] {
            let mut a = Explorer::default();
            l.act(&mut w, &mut a, aim(side), false, Some(Command::Use));
            let pack = |text: &str| {
                let mut chars = text.chars();
                std::array::from_fn(|_| chars.next().unwrap_or('\0'))
            };
            for (i, text) in [narrow, wide, "水☂12345678", "!.,:!.,:!.,:!!!"]
                .into_iter()
                .enumerate()
            {
                l.act(
                    &mut w,
                    &mut a,
                    aim(side),
                    false,
                    Some(Command::WriteSign(i as u8, pack(text))),
                );
            }
            let lines = l.furnishings.signs.face(&P, side < 0.).unwrap();
            assert_eq!(lines[0], narrow);
            assert_eq!(lines[1], if hanging { "" } else { wide });
            assert_eq!(lines[2], "水☂12345678");
            assert_eq!(lines[3], "!.,:!.,:!.,:!!!");
            let bad = Command::EditSign {
                row: 0,
                expected: pack(narrow),
                text: ['水'; 15],
            };
            l.act(&mut w, &mut a, aim(side), false, Some(bad));
            assert_eq!(
                l.furnishings.signs.face(&P, side < 0.).unwrap()[0],
                if hanging {
                    narrow.into()
                } else {
                    "水".repeat(15)
                }
            );
            l.act(&mut w, &mut a, aim(side), false, Some(Command::Close));
        }
    }
}

#[test]
fn erasing_text_keeps_the_pigment_but_replacing_the_sign_releases_it() {
    let mut life = Life::default();
    let mut world = World::new(7);
    let mut a = Explorer::default();
    let use_front = |l: &mut Life, w: &mut World, a: &mut Explorer| {
        l.act(w, a, aim(1.), false, Some(Command::Use));
    };
    assert!(life.change(&mut world, P, Block::StandingSign));
    let red = Some(stack(351, 1));
    a.pack.items.belt[0] = red;
    use_front(&mut life, &mut world, &mut a);
    assert_eq!(a.station, Station::Sign(P));
    assert_eq!(a.pack.items.belt[0], red);
    life.act(&mut world, &mut a, aim(1.), false, Some(edit(1, '\0', 'F')));
    life.act(&mut world, &mut a, aim(1.), false, Some(Command::Close));
    let plain = serde_json::to_value(&life.furnishings.signs).unwrap();
    for (set, held) in [
        (ItemSet::Switches, red),
        (ItemSet::Current, Some(Stack::one(601))),
        (
            ItemSet::Current,
            Some(Stack {
                count: 0,
                ..stack(351, 1)
            }),
        ),
        (
            ItemSet::Current,
            Some(Stack {
                count: 65,
                ..stack(351, 1)
            }),
        ),
        (ItemSet::Current, Some(stack(351, 16))),
        (ItemSet::Current, Some(stack(351, u64::MAX))),
    ] {
        a.item_set = set;
        a.pack.items.belt[0] = held;
        use_front(&mut life, &mut world, &mut a);
        assert_eq!(a.pack.items.belt[0], held);
        assert_eq!(
            plain,
            serde_json::to_value(&life.furnishings.signs).unwrap()
        );
        life.act(&mut world, &mut a, aim(1.), false, Some(Command::Close));
    }
    a.pack.items.belt[0] = red;
    let outside = Aim {
        feet: [0., 0., 0.],
        ..aim(1.)
    };
    life.act(&mut world, &mut a, outside, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], red);
    use_front(&mut life, &mut world, &mut a);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(life.furnishings.signs.dye(&P, false), 1);
    let painted = serde_json::to_value(&life.furnishings.signs).unwrap();
    assert_eq!(painted[0][1]["front"], plain[0][1]);
    assert!(painted[0][1].get("back").is_none());
    assert_eq!(painted[0][1]["dyes"], serde_json::json!([1, 0]));
    for bad in [[0, 0], [0, 16], [255, 1]] {
        let mut invalid = painted.clone();
        invalid[0][1]["dyes"] = serde_json::json!(bad);
        assert!(serde_json::from_value::<rustcraft_survival::furnishings::Signs>(invalid).is_err());
    }
    life = reload(&life);
    use_front(&mut life, &mut world, &mut a);
    life.act(&mut world, &mut a, aim(1.), false, Some(edit(1, 'F', '\0')));
    life = reload(&life);
    assert!(life.furnishings.signs[&P].iter().all(String::is_empty));
    assert_eq!(life.furnishings.signs.dye(&P, false), 1);
    life.act(&mut world, &mut a, aim(1.), false, Some(edit(1, '\0', 'F')));
    life.act(&mut world, &mut a, aim(1.), false, Some(Command::Close));
    a.pack.items.belt[0] = Some(Stack::one(351));
    use_front(&mut life, &mut world, &mut a);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(
        plain,
        serde_json::to_value(&life.furnishings.signs).unwrap()
    );
    a.pack.items.belt[0] = red;
    use_front(&mut life, &mut world, &mut a);
    assert_eq!(life.furnishings.signs.dye(&P, false), 1);
    assert!(life.change(&mut world, P, Block::StandingSign.with_waterlogged(true)));
    assert_eq!(life.furnishings.signs.dye(&P, false), 1);
    assert!(life.change(&mut world, P, Block::Air));
    assert!(life.change(&mut world, P, Block::StandingSign));
    assert_eq!(life.furnishings.signs.dye(&P, false), 0);
}

#[test]
fn glow_and_ordinary_ink_alter_only_the_written_face_without_replacing_the_dye() {
    use rustcraft_survival::life::FieldAction;
    use rustcraft_survival::progress::Mode;
    for mount in [
        Mount::Post,
        Mount::Wall,
        Mount::Parallel,
        Mount::Converging,
        Mount::Bracket,
    ] {
        for free in [false, true] {
            let (mut l, mut w, mut a) = (Life::default(), World::new(19), Explorer::default());
            if free {
                a.mode = Mode::Creative;
            }
            let board = Board {
                kind: 9,
                mount,
                rotation: if mount == Mount::Bracket { 12 } else { 0 },
                wet: true,
            };
            assert!(l.change(&mut w, P, board.block().unwrap()));
            let two = mount != Mount::Wall;
            let count = if mount.hanging() { 10 } else { 15 };
            for side in [1., -1.] {
                if side < 0. && !two {
                    continue;
                }
                a.pack.items.belt[0] = Some(Stack::one(602));
                l.act(&mut w, &mut a, aim(side), false, Some(Command::Use));
                assert_eq!(a.station, Station::Sign(P));
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(602)));
                l.act(
                    &mut w,
                    &mut a,
                    aim(side),
                    false,
                    Some(edit_columns(0, '\0', 'X', count)),
                );
                l.act(&mut w, &mut a, aim(side), false, Some(Command::Close));
            }
            let side = if two { -1. } else { 1. };
            let use_ink =
                |life: &mut Life, world: &mut World, actor: &mut Explorer, stack: Stack| {
                    actor.pack.items.belt[0] = Some(stack);
                    life.act(world, actor, aim(side), false, Some(Command::Use))
                        .field_action
                };
            assert_eq!(
                use_ink(&mut l, &mut w, &mut a, Stack::one(602)),
                Some(FieldAction::Ink { glow: true })
            );
            assert_eq!(a.pack.items.belt[0], free.then(|| Stack::one(602)));
            assert_eq!(l.furnishings.signs.glowing(&P, false), !two);
            assert_eq!(l.furnishings.signs.glowing(&P, true), two);
            assert_eq!(use_ink(&mut l, &mut w, &mut a, Stack::one(602)), None);
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(602)));
            l.act(&mut w, &mut a, aim(side), false, Some(Command::Close));
            use_ink(&mut l, &mut w, &mut a, stack(351, 14));
            l = reload(&l);
            assert_eq!(l.furnishings.signs.dye(&P, two), 14);
            assert!(l.furnishings.signs.glowing(&P, two));
            assert!(l.furnishings.view(aim(side).feet).signs.glowing(&P, two));
            assert!(!l.furnishings.view([118., 115., 4.]).signs.glowing(&P, two));
            a.item_set = ItemSet::Inscriptions;
            assert_eq!(use_ink(&mut l, &mut w, &mut a, Stack::one(601)), None);
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(601)));
            assert!(l.furnishings.signs.glowing(&P, two));
            l.act(&mut w, &mut a, aim(side), false, Some(Command::Close));
            a.item_set = ItemSet::Current;
            assert_eq!(
                use_ink(&mut l, &mut w, &mut a, Stack::one(601)),
                Some(FieldAction::Ink { glow: false })
            );
            assert_eq!(a.pack.items.belt[0], free.then(|| Stack::one(601)));
            l = reload(&l);
            assert_eq!(l.furnishings.signs.dye(&P, two), 14);
            assert!(!l.furnishings.signs.glowing(&P, two));
            assert!(
                serde_json::to_value(&l.furnishings.signs).unwrap()[0][1]
                    .get("glow")
                    .is_none()
            );
            assert_eq!(
                use_ink(&mut l, &mut w, &mut a, Stack::one(602)),
                Some(FieldAction::Ink { glow: true })
            );
            assert!(l.change(&mut w, P, Block::Air));
            assert!(!l.furnishings.signs.glowing(&P, two));
        }
    }
}

#[test]
fn only_attached_lit_faces_can_survive_a_save_or_scene_update() {
    use rustcraft_survival::furnishings::Signs;
    let before = serde_json::json!([[P,{"front":["front","","",""],"glow":[true,false]}]]);
    let mut s: Signs = serde_json::from_value(before.clone()).unwrap();
    assert_eq!(serde_json::to_value(&s).unwrap(), before);
    for mask in [
        serde_json::json!([false, false]),
        serde_json::json!([true]),
        serde_json::json!([true, 2]),
    ] {
        let mut bad = before.clone();
        bad[0][1]["glow"] = mask;
        assert!(serde_json::from_value::<Signs>(bad).is_err());
    }
    let other = [1, 2, 3];
    s.insert(other, Default::default());
    assert!(!s.receive_glow(vec![(other, [true, false]), (P, [false, true])]));
    assert!(!s.receive_glow(vec![(P, [true, false]); 2]));
    assert!(s.glowing(&P, false));
    s.insert(P, Default::default());
    assert!(!s.glowing(&P, false));
}

#[test]
fn a_survival_player_uses_glow_ink_only_on_the_side_with_text() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(19), Explorer::default());
    assert!(l.change(&mut w, P, Block::StandingSign));
    l.furnishings.signs.insert(
        P,
        ["Hello".into(), String::new(), String::new(), String::new()],
    );
    a.pack.items.belt[0] = Some(Stack::one(602));
    l.act(&mut w, &mut a, aim(1.), false, Some(Command::Use));
    let sign = serde_json::to_value(&l.furnishings.signs).unwrap();
    assert_eq!(
        (a.pack.items.belt[0], sign[0][1]["glow"].clone()),
        (None, serde_json::json!([true, false]))
    );
}
