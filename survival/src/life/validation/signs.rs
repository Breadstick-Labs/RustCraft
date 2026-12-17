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
