use super::*;

const SIGN: Cell = [0, 117, -2];

fn edit(row: u8, before: char, after: char) -> Command {
    Command::EditSign {
        row,
        expected: [before; 15],
        text: [after; 15],
    }
}

#[test]
fn independent_editors_conflict_only_on_the_line_they_saw_and_cannot_target_a_replacement() {
    let aim = Aim {
        hit: Some((SIGN, [0, 117, -1])),
        ..AIM
    };
    for block in [Block::StandingSign, Block::WallSign] {
        for row in 0..4 {
            let mut w = World::new(313);
            let mut l = Life::default();
            w.set(0, 116, -2, Block::Stone);
            w.set(0, 117, -3, Block::Stone);
            assert!(l.change(&mut w, SIGN, block));
            let mut a = Explorer {
                owner: 1,
                ..Default::default()
            };
            let mut b = Explorer {
                owner: 2,
                ..Default::default()
            };
            for actor in [&mut a, &mut b] {
                l.act(&mut w, actor, aim, false, Some(Command::Use));
                assert_eq!(actor.station, Station::Sign(SIGN));
            }
            let next = (row + 1) % 4;
            l.act(&mut w, &mut a, aim, false, Some(edit(row, '\0', '水')));
            l.act(&mut w, &mut b, aim, false, Some(edit(row, '\0', 'B')));
            l.act(&mut w, &mut b, aim, false, Some(edit(next, '\0', '海')));
            let conflict = &l.furnishings.signs[&SIGN];
            let kept = conflict[row as usize].clone();
            let adjacent = conflict[next as usize].clone();
            assert_eq!(kept, "水".repeat(15));
            assert_eq!(adjacent, "海".repeat(15));

            // Once the second editor sees the change they can save deliberately.
            l.act(&mut w, &mut b, aim, false, Some(edit(row, '水', 'β')));
            let copy: Life = reload(&l);
            let saved = &copy.furnishings.signs[&SIGN];
            assert_eq!(saved[row as usize], "β".repeat(15));
            assert_eq!(saved[next as usize], adjacent);
            assert!(l.change(&mut w, SIGN, Block::Air));
            assert!(l.change(&mut w, SIGN, block));
            l.act(&mut w, &mut a, aim, false, Some(edit(next, '\0', 'X')));
            let closed = matches!(a.station, Station::Closed);
            let clean = l
                .furnishings
                .signs
                .get(&SIGN)
                .is_none_or(|lines| lines.iter().all(String::is_empty));
            assert!(closed && clean);
            record(
                "sign_edit",
                format!("{block:?}/{row}"),
                json!({
                    "kept": kept, "neighbor": adjacent, "saved": saved,
                    "closed":closed, "clean":clean
                }),
            );
        }
    }
}

#[test]
fn every_board_keeps_its_faces_material_and_writing_space_after_reload() {
    use rustcraft_voxel::signs::Mount;
    let mut w = World::new(318);
    for &block in Block::ALL.iter().filter(|b| b.is_sign()) {
        let board = block.sign().unwrap();
        let mut l = Life::default();
        w.set(SIGN[0], SIGN[1], SIGN[2], block);
        let [x, _, z] = board.normal();
        let mut surplus = Vec::new();
        let two = board.mount != Mount::Wall;
        for side in [1., -1.] {
            let mut actor = Explorer::default();
            let aim = Aim {
                feet: [0.5 + side * 2. * x, 116., -1.5 + side * 2. * z],
                direction: [-side * x, 0., -side * z],
                hit: Some((SIGN, [0, 117, -1])),
                ..AIM
            };
            l.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(actor.station, Station::Sign(SIGN));
            assert_eq!(actor.editing_back(), two && side < 0.);
            if !two && side < 0. {
                continue;
            }
            let letter = if side > 0. { 'F' } else { 'B' };
            let line = |n| std::array::from_fn(|i| if i < n { letter } else { '\0' });
            for (row, len) in [(0, 10), (1, 15)] {
                l.act(
                    &mut w,
                    &mut actor,
                    aim,
                    false,
                    Some(Command::WriteSign(row, line(len))),
                );
            }
            let text = l
                .furnishings
                .signs
                .face(&SIGN, actor.editing_back())
                .unwrap();
            assert_eq!(text[0], letter.to_string().repeat(10));
            assert_eq!(text[1].is_empty(), board.mount.hanging());
            surplus.push(text[1].chars().count());
        }
        let saved: Life = reload(&l);
        let text = &saved.furnishings.signs;
        let front = &text[&SIGN][0];
        let back = text.face(&SIGN, true).map(|lines| &lines[0]);
        assert_eq!(front, "FFFFFFFFFF");
        assert_eq!(back.is_some(), two);
        let item = crate::placement::pick(block).unwrap();
        record(
            "sign_pose",
            block.state_id(),
            json!({
                "mount":format!("{:?}",board.mount), "turn":board.rotation, "wet":board.wet,
                "front":front, "back":back, "long":surplus, "fuel":item.fuel_ticks()
            }),
        );
    }
}

#[test]
fn color_changes_cover_all_four_rows_of_only_the_target_side() {
    use rustcraft_voxel::signs::{Board, Mount};
    let mut w = World::new(318);
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        for mount in [
            Mount::Post,
            Mount::Wall,
            Mount::Parallel,
            Mount::Converging,
            Mount::Bracket,
        ] {
            let board = Board {
                kind: 5,
                mount,
                rotation: if mount == Mount::Bracket { 12 } else { 0 },
                wet: true,
            };
            let block = board.block().unwrap();
            w.set(SIGN[0], SIGN[1], SIGN[2], block);
            let [x, _, z] = board.normal();
            let mut l = Life::default();
            let mut expected = [0; 2];
            let mut writer = Explorer {
                mode,
                ..Default::default()
            };
            for back in [false, true] {
                if back && mount == Mount::Wall {
                    continue;
                }
                let direction = if back { -1. } else { 1. };
                let aim = Aim {
                    feet: [0.5 + direction * 2. * x, 116., -1.5 + direction * 2. * z],
                    direction: [-direction * x, 0., -direction * z],
                    hit: Some((SIGN, [0, 117, -1])),
                    ..AIM
                };
                writer.pack.items.belt[0] = None;
                l.act(&mut w, &mut writer, aim, false, Some(Command::Use));
                assert_eq!(writer.editing_back(), back);
                for row in 0..4 {
                    let mut text = ['\0'; 15];
                    text[0] = if back { 'B' } else { 'F' };
                    text[1] = char::from(b'1' + row);
                    l.act(
                        &mut w,
                        &mut writer,
                        aim,
                        false,
                        Some(Command::WriteSign(row, text)),
                    );
                }
                l.act(&mut w, &mut writer, aim, false, Some(Command::Close));
                // Finish the first side in red. The next face must retain
                // that color through every distinct hue and the black reset.
                for dye in (2..16).chain([0, 1]) {
                    let mut a = Explorer {
                        mode,
                        ..Default::default()
                    };
                    let pigment = Stack::dye(dye).unwrap();
                    a.pack.items.belt[0] = Some(Stack {
                        count: 2,
                        ..pigment
                    });
                    l.time += 1;
                    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
                    assert_eq!(a.station, Station::Closed);
                    assert_eq!(a.journal.used[&pigment.id], 1);
                    let hand = a.pack.items.belt[0].unwrap().count;
                    assert_eq!(hand, if mode == Mode::Creative { 2 } else { 1 });
                    let gesture = a.interaction.gesture(l.time);
                    assert_eq!(
                        gesture.audible(l.time - 1, l.time, 0.),
                        Some((ActionSound::Brush, 1.))
                    );
                    assert_eq!(gesture.audible(l.time - 1, l.time, 16.), None);
                    expected[back as usize] = dye;
                    let saved: Life = reload(&l);
                    let mut sides = Vec::new();
                    for face in [false, true] {
                        let signs = &saved.furnishings.signs;
                        sides.push(signs.dye(&SIGN, face));
                        if !face || back {
                            let lines = signs.face(&SIGN, face).unwrap();
                            for (i, line) in lines.iter().enumerate() {
                                assert_eq!(
                                    line,
                                    &format!("{}{}", if face { "B" } else { "F" }, i + 1)
                                );
                            }
                        }
                    }
                    assert_eq!(sides, expected);
                    assert_eq!(w.get(SIGN[0], SIGN[1], SIGN[2]), block);
                    l.time += 1;
                    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
                    assert_eq!(a.pack.items.belt[0].unwrap().count, hand);
                    assert_eq!(a.journal.used[&pigment.id], 1);
                    assert_eq!(
                        a.interaction
                            .gesture(l.time)
                            .audible(l.time - 1, l.time, 0.),
                        None
                    );
                    record(
                        "sign_dye",
                        format!("{mode:?}/{mount:?}/{back}/{dye}"),
                        json!({
                            "dyes":sides,"hand":hand,"uses":a.journal.used[&pigment.id],
                            "wet":block.is_waterlogged(),"rows":saved.furnishings.signs.face(&SIGN,back)
                        }),
                    );
                }
            }
        }
    }
}
