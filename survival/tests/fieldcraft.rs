use rustcraft_survival::{
    Furnace, Stack,
    life::{Aim, Body, Command, Explorer, Life, Station},
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

fn aim(hit: [i32; 3], adjacent: [i32; 3]) -> Aim {
    Aim {
        feet: [0.5, 119., 0.5],
        direction: [1., 0., 0.],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    }
}
fn drops(l: &Life, id: u16) -> usize {
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Drop(s) if s.id == id))
        .count()
}
fn write(s: &str, row: u8) -> Command {
    let mut line = ['\0'; 15];
    for (slot, c) in line.iter_mut().zip(s.chars()) {
        *slot = c;
    }
    Command::WriteSign(row, line)
}
#[test]
fn reel_only_during_a_bite_then_cook_the_catch() {
    let (mut w, mut l, mut e) = (World::new(9), Life::default(), Explorer::default());
    let mut a = aim([0, 119, 0], [1, 119, 0]);
    a.direction = [0.85, -0.52, 0.];
    for x in -1..=10 {
        for z in -1..=1 {
            w.set(x, 118, z, Block::Water);
            for y in 119..124 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    e.pack.items.belt[0] = Some(Stack::one(346));
    l.act(&mut w, &mut e, a, false, Some(Command::Use));
    assert!(l.furnishings.lines.contains_key(&e.owner));
    l.act(&mut w, &mut e, a, false, Some(Command::Use));
    assert_eq!(drops(&l, 349), 0);
    assert_eq!(e.journal.used.get(&346), Some(&1));
    l.tick(&mut w, &[]);
    l.act(&mut w, &mut e, a, false, Some(Command::Use));
    let bite = l.furnishings.lines[&e.owner].nibble;
    while l.time < bite {
        l.tick(&mut w, &[]);
    }
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert!(l.furnishings.lines[&e.owner].biting(l.time));
    l.act(&mut w, &mut e, a, false, Some(Command::Use));
    assert_eq!(e.pack.items.belt[0].unwrap().damage(), 1);
    assert_eq!(drops(&l, 349), 1);
    assert!(l.furnishings.lines.is_empty());
    let raw = l
        .entities
        .iter()
        .find_map(|e| match e.body {
            Body::Drop(s) if s.id == 349 => Some(s),
            _ => None,
        })
        .unwrap();
    let mut f = Furnace {
        input: Some(raw),
        fuel: Some(Stack::one(263)),
        ..Default::default()
    };
    for _ in 0..200 {
        f.tick();
    }
    assert_eq!(f.output, Some(Stack::one(350)));
}
#[test]
fn reachable_furniture_can_be_placed_edited_heard_and_recovered_after_reload() {
    let (mut w, mut l, mut e) = (World::new(66), Life::default(), Explorer::default());
    let (wall, board) = ([3, 120, 0], [2, 120, 0]);
    w.set(3, 120, 0, Block::Stone);
    w.set(2, 120, 0, Block::Air);
    let a = aim(wall, board);
    e.pack.items.belt[0] = Some(Stack::one(323));
    l.act(&mut w, &mut e, a, false, Some(Command::Use));
    assert!(matches!(e.station,Station::Sign(p) if p==board));
    assert_eq!(w.get(2, 120, 0), Block::OakWallSignW);
    assert!(e.pack.items.belt[0].is_none());
    let hand = aim(board, [1, 120, 0]);
    for (row, s) in ["North shore", "Camp", "食堂", "↦"].into_iter().enumerate() {
        l.act(&mut w, &mut e, hand, false, Some(write(s, row as u8)));
    }
    let distant = Aim {
        feet: [80., 119., 0.5],
        ..hand
    };
    l.act(&mut w, &mut e, distant, false, Some(write("wrong", 0)));
    l.act(&mut w, &mut e, a, false, Some(write("behind wall", 0)));
    assert_eq!(
        l.furnishings.signs[&board],
        ["North shore", "Camp", "食堂", "↦"]
    );
    l.act(&mut w, &mut e, hand, false, Some(Command::Close));
    let pa = aim([3, 120, 1], [2, 120, 1]);
    w.set(3, 120, 1, Block::Stone);
    w.set(2, 120, 1, Block::Air);
    e.pack.items.belt[0] = Some(Stack::one(321));
    l.act(&mut w, &mut e, pa, false, Some(Command::Use));
    assert_eq!(l.furnishings.paintings.len(), 1);
    assert!(e.pack.items.belt[0].is_none());
    let music = aim([1, 119, 2], [1, 119, 1]);
    w.set(1, 119, 2, Block::Jukebox);
    e.pack.items.belt[0] = Some(Stack::one(2264));
    l.act(&mut w, &mut e, music, false, Some(Command::Use));
    assert!(e.pack.items.belt[0].is_none());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("region");
    w.save(&path).unwrap();
    let mut w = World::load(&path).unwrap();
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert!(l.furnishings.view(distant.feet).signs.is_empty());
    assert_eq!(l.furnishings.view(a.feet).signs[&board][2], "食堂");
    let mut heard = false;
    for _ in 0..10 {
        l.tick(&mut w, &[a.feet, a.feet]);
        heard |= l.notes.iter().any(|n| n.at == [1, 119, 2]);
    }
    assert!(heard);
    l.act(&mut w, &mut e, music, false, Some(Command::Use));
    l.act(&mut w, &mut e, music, false, Some(Command::Use));
    assert_eq!(drops(&l, 2264), 1);
    l.act(&mut w, &mut e, pa, false, Some(Command::Attack));
    assert_eq!(drops(&l, 321), 1);
    assert!(l.furnishings.paintings.is_empty());
    assert_eq!(w.get(3, 120, 1), Block::Stone);
    w.set(3, 120, 0, Block::Air);
    while !l.time.is_multiple_of(20) {
        l.tick(&mut w, &[a.feet]);
    }
    assert!(l.furnishings.signs.is_empty());
    assert_eq!(w.get(2, 120, 0), Block::Air);
    assert_eq!(drops(&l, 323), 1);
}
#[test]
fn an_arrow_without_a_shooter_does_not_award_a_disc() {
    use rustcraft_survival::life::Creature;
    let mut w = World::new(73);
    let mut life = Life::default();
    let feet = [0.5, 119., 0.5];
    for x in -2..=6 {
        for y in 119..=123 {
            w.set(x, y, 0, Block::Air);
        }
        w.set(x, 118, 0, Block::Stone);
    }
    life.entity([4.5, 119., 0.5], Body::Creature(Creature::Creeper), 4);
    life.entity(
        [3.2, 119.85, 0.5],
        Body::Missile {
            velocity: [1.6, 0., 0.],
            arrow: true,
        },
        1,
    );
    life.tick(&mut w, &[feet]);
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Creeper)))
    );
    assert!(
        !life
            .entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if (2256..=2267).contains(&s.id)))
    );
}
#[test]
fn hunger_gates_running_and_only_creative_can_pick_blocks() {
    let (mut w, mut l, mut e) = (World::new(13), Life::default(), Explorer::default());
    let a = aim([2, 119, 0], [1, 119, 0]);
    w.set(2, 119, 0, Block::Bookshelf);
    assert!(e.running(true, 1., false));
    e.vitals.food = 6;
    assert!(!e.running(true, 1., false));
    e.vitals.food = 20;
    assert!(!e.running(true, 1., true));
    assert!(!e.running(true, -1., false));
    l.act(&mut w, &mut e, a, false, Some(Command::PickBlock));
    assert!(e.pack.items.belt[0].is_none());
    e.mode = Mode::Creative;
    l.act(&mut w, &mut e, a, false, Some(Command::PickBlock));
    assert_eq!(e.pack.items.belt[0], Some(Stack::one(47)));
    e.mode = Mode::Survival;
    l.act(&mut w, &mut e, a, false, Some(Command::Toss));
    l.act(&mut w, &mut e, a, false, Some(Command::Toss));
    assert!(e.pack.items.belt[0].is_none());
    assert_eq!(drops(&l, 47), 1);
}
