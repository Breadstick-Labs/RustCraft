//! Real inventory clicks, nested components, world ticks and two restarts.
use super::*;
use rustcraft_survival::fireworks::{ROCKET, Rocket, STAR};

fn click(g: &mut Game, slot: Slot) {
    g.step(Some(Command::Click(slot, false)));
}

fn make(g: &mut Game, layout: &[(u8, u8)]) {
    for &(belt, cell) in layout {
        let input = g.actor.pack.items.belt[belt as usize].unwrap();
        click(g, Slot::Belt(belt));
        click(g, Slot::Grid(cell));
        assert_eq!(g.actor.pack.grid.slots[cell as usize], Some(input));
        assert!(g.actor.pack.cursor.is_none());
    }
    click(g, Slot::CraftResult);
    assert!(g.actor.pack.grid.slots.iter().all(Option::is_none));
}

#[test]
fn mix_pack_recolor_and_launch_after_a_checkpoint() {
    let mut g = Game::new(927);
    g.actor.pack.items.belt[..8].copy_from_slice(&[
        stack(287, 1),
        stack(334, 1),
        stack(289, 1),
        stack(289, 1),
        Stack::dye(1),
        stack(339, 1),
        Stack::dye(13),
        stack(4, 62),
    ]);
    g.press(0, Command::Inventory);
    make(&mut g, &[(0, 0), (1, 3)]);
    assert_eq!(g.actor.pack.items.belt[0], stack(780, 1));
    make(&mut g, &[(2, 0), (4, 1)]);
    assert_eq!(g.actor.pack.items.belt[1].unwrap().id, STAR);
    make(&mut g, &[(1, 0), (3, 1), (5, 3)]);
    let rockets = g.actor.pack.items.belt[1].unwrap();
    let charge = Rocket::read(rockets.meta).unwrap();
    assert_eq!((rockets.id, rockets.count), (ROCKET, 3));
    assert_eq!(
        (charge.flight, charge.stars, charge.burst.colors),
        (1, 1, 2)
    );

    // Three rockets leave space for exactly 61 pieces of cobblestone.
    click(&mut g, Slot::Belt(1));
    click(&mut g, Slot::Belt(0));
    click(&mut g, Slot::Belt(7));
    click(&mut g, Slot::Belt(0));
    assert_eq!(g.actor.pack.cursor, stack(4, 1));
    click(&mut g, Slot::Belt(7));
    let full = g.actor.pack.items.belt[0].unwrap();
    assert_eq!(full.bundle_weight(), Some(64));
    make(&mut g, &[(0, 0), (6, 4)]);
    let dyed = Stack { id: 783, ..full };
    assert_eq!(g.actor.pack.items.belt[0], Some(dyed));
    g.press(0, Command::Close);
    g.reload();
    g.inventory(&[Some(dyed), None, None, None, None, None, None, stack(4, 1)]);

    g.press(0, Command::Inventory);
    let unload = |g: &Game| g.actor.pack.guarded_click(Slot::Belt(0), true).unwrap();
    let old = unload(&g);
    g.step(Some(old));
    assert_eq!(g.actor.pack.cursor, stack(4, 61));
    click(&mut g, Slot::Belt(7));
    g.step(Some(old));
    assert!(g.actor.pack.cursor.is_none());
    g.step(Some(unload(&g)));
    assert_eq!(g.actor.pack.cursor, Some(rockets));
    click(&mut g, Slot::Belt(1));
    g.press(0, Command::Close);
    let empty = stack(783, 1);
    g.inventory(&[
        empty,
        Some(rockets),
        None,
        None,
        None,
        None,
        None,
        stack(4, 62),
    ]);

    g.player.pitch = -1.;
    g.press(1, Command::Use);
    let fuse = |g: &Game| {
        g.life.entities.iter().find_map(|e| match e.form {
            Form::Rocket { meta, fuse, .. } if meta == rockets.meta && fuse > 0 => Some(fuse),
            _ => None,
        })
    };
    let ticks = fuse(&g).unwrap();
    assert!((20..=31).contains(&ticks));
    let altitude = |g: &Game| {
        g.life
            .entities
            .iter()
            .find(|e| matches!(e.form, Form::Rocket { .. }))
            .unwrap()
            .at[1]
    };
    let start = altitude(&g);
    assert!(start > 116.);
    g.wait(2);
    assert_eq!(fuse(&g), Some(ticks - 2));
    assert!(altitude(&g) > start);
    g.reload();
    assert_eq!(fuse(&g), Some(ticks - 2));
    g.wait(60);
    assert!(
        !g.life
            .entities
            .iter()
            .any(|e| matches!(e.form, Form::Rocket { .. }))
    );
    let rest = Some(Stack {
        count: 2,
        ..rockets
    });
    g.inventory(&[empty, rest, None, None, None, None, None, stack(4, 62)]);
    assert_eq!(g.actor.journal.made[&ROCKET], 3);
}
