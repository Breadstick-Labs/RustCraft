use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life, equipment::cauldron_hint},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player};
const CENTER: [i32; 3] = [0, 116, -2];

fn place(hand: Stack, mode: Mode, level: u8) -> (World, Life, Explorer, Player) {
    let mut w = World::new(45);
    w.set(0, 116, -2, Block::cauldron(level));
    for z in -3..=1 {
        w.set(0, 115, z, Block::Stone);
    }
    let mut p = Player::in_world(&w);
    p.relocate([0.5, 116., 0.2]);
    p.pitch = -0.55;
    p.yaw = 0.;
    p.slot = 6;
    let mut a = Explorer::default();
    a.mode = mode;
    a.pack.items.belt[p.slot] = Some(hand);
    (w, Life::default(), a, p)
}
fn press(
    w: &mut World,
    l: &mut Life,
    a: &mut Explorer,
    p: &Player,
    cmd: Command,
) -> Option<[i32; 3]> {
    let t = placement::target(w, p, a.pack.items.belt[p.slot]).unwrap();
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        hit: Some(t.hit),
        slot: p.slot,
        can_place: t.clear_of(p),
    };
    l.act_from(w, a, aim, false, Some(cmd), Some(p)).changed
}

#[test]
fn a_single_wash_removes_color_and_one_water_level_without_spending_or_duplicating_armor() {
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        for level in 0..=3 {
            for meta in [1, 0x1000000, 0xA06541] {
                let hand = Stack {
                    meta,
                    ..Stack::one(512)
                };
                let (mut w, mut l, mut a, p) = place(hand, mode, level);
                let hint = cauldron_hint(Block::cauldron(level), hand, "Use").unwrap();
                assert_eq!(hint.starts_with("Use to wash"), level > 0);
                let event = press(&mut w, &mut l, &mut a, &p, Command::Use);
                assert_eq!(event, (level > 0).then_some(CENTER));
                assert_eq!(l.take_changes(), event.into_iter().collect::<Vec<_>>());
                for command in [Command::RepeatUse, Command::Use] {
                    assert!(press(&mut w, &mut l, &mut a, &p, command).is_none());
                }
                let expected = if level > 0 { Stack::one(512) } else { hand };
                assert_eq!(a.pack.items.belt[p.slot], Some(expected));
                assert_eq!(a.pack.items.belt.iter().flatten().count(), 1);
                assert!(a.pack.items.bag.iter().all(Option::is_none));
                assert!(l.entities.is_empty());
                assert_eq!(w.get(0, 116, -2), Block::cauldron(level.saturating_sub(1)));
                assert_eq!(
                    a.journal.used.get(&512).copied().unwrap_or_default(),
                    u32::from(level > 0)
                );
            }
        }
    }
}

#[test]
fn washing_leaves_dry_plain_invalid_covered_and_foreign_items_unchanged() {
    let dyed = Stack {
        meta: 0x884422,
        ..Stack::one(512)
    };
    for (s, covered) in [
        (Stack::one(512), false),
        (Stack::one(418), false),
        (
            Stack {
                meta: 0x1000001,
                ..dyed
            },
            false,
        ),
        (Stack { count: 2, ..dyed }, false),
        (dyed, true),
    ] {
        let (mut w, mut l, mut a, p) = place(s, Mode::Survival, 3);
        if covered {
            w.set(0, 116, -1, Block::Stone);
        }
        assert!(press(&mut w, &mut l, &mut a, &p, Command::Use).is_none());
        assert_eq!(a.pack.items.belt[p.slot], Some(s));
        assert_eq!(w.get(0, 116, -2), Block::CauldronFull);
        assert!(l.entities.is_empty());
        assert!(l.take_changes().is_empty());
    }
}
