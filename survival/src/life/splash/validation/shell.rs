use super::*;
use crate::alchemy::{Effect, SHELL};

#[test]
fn turtle_shell_pays_exactly_275_points_before_breaking() {
    let shell = Stack::one(SHELL);
    let mut actor = Explorer::default();
    let head = &mut actor.gear;
    head.armor[0] = Some(shell);
    assert_eq!(head.armor_points(), 2);
    assert_eq!(crate::item(SHELL).unwrap().wear, 275);
    for n in 1..=275 {
        let _ = head.reduce_damage(1., 0, true, 0);
        if n < 275 {
            let worn = head.armor[0].unwrap();
            assert_eq!(worn.damage(), n);
            assert!(worn.valid());
            if n == 274 {
                head.armor = reload(&head.armor);
                assert_eq!(head.armor[0], Some(worn));
            }
        }
    }
    assert_eq!(head.armor[0], None);
    let mut last = Some(Stack { meta: 273, ..shell });
    crate::wear_tool(&mut last, 2);
    assert!(last.is_none());
    let mut burst = Some(shell);
    crate::wear_tool(&mut burst, u16::MAX);
    assert!(burst.is_none());
    let spent = Stack { meta: 275, ..shell };
    assert!(!spent.valid());
    assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&spent).unwrap()).is_err());
    for (incoming, cost) in [
        (0u8, 0),
        (1, 1),
        (3, 1),
        (4, 1),
        (7, 1),
        (8, 2),
        (11, 2),
        (12, 3),
        (25, 6),
        (255, 63),
    ] {
        head.armor[0] = Some(shell);
        let _ = head.reduce_damage(f32::from(incoming), 0, false, 0);
        assert_eq!(head.armor[0], Some(shell));
        let _ = head.reduce_damage(f32::from(incoming), 0, true, 0);
        assert_eq!(head.armor[0].unwrap().damage(), cost);
        record(
            "shell",
            incoming,
            json!({"incoming":incoming,"wear":cost,"budget":275}),
        );
    }
}

#[test]
fn turtle_shell_recharges_in_the_air_and_does_not_wear_in_water() {
    let shell = Stack::one(SHELL);
    let mut a = Explorer::default();
    let mut l = Life::default();
    let mut w = arena();
    a.pack.items.belt[0] = Some(shell);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Inventory));
    assert!(matches!(a.station, Station::Pack));
    l.time += 1;
    l.act(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::QuickMove(Slot::Belt(0))),
    );
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(a.gear.armor, [Some(shell), None, None, None]);
    let step = |l: &mut Life, a: &mut Explorer, w: &mut World| {
        l.time += 1;
        l.tick_survival(w, a, AIM.feet, Default::default(), false);
    };
    step(&mut l, &mut a, &mut w);
    assert_eq!(a.gear.active(Effect::WaterBreathing), Some(0));
    let full = a.vitals.air;
    w.set(0, 113, 0, Block::Water);
    for _ in 0..200 {
        step(&mut l, &mut a, &mut w);
        assert_eq!(a.vitals.air, full);
    }
    assert_eq!(a.gear.active(Effect::WaterBreathing), None);
    step(&mut l, &mut a, &mut w);
    assert!(a.vitals.air < full);
    w.set(0, 113, 0, Block::Air);
    step(&mut l, &mut a, &mut w);
    assert_eq!(a.gear.active(Effect::WaterBreathing), Some(0));
    assert_eq!(a.gear.armor[0], Some(shell));
}

#[test]
fn last_point_and_two_shell_repair_use_the_java_budget() {
    use crate::{
        CraftGrid,
        labels::{Durability, durability},
    };
    let worn = |meta| Stack {
        meta,
        ..Stack::one(SHELL)
    };
    for (damage, remaining) in [(0, 275), (1, 274), (273, 2), (274, 1)] {
        assert_eq!(
            durability(worn(damage)),
            Some(Durability {
                remaining,
                total: 275
            })
        );
    }
    for big in [false, true] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(worn(274));
        grid.slots[1] = Some(worn(273));
        // One plus two points survive, then five percent of 275 adds 13.
        assert_eq!(grid.result(big), Some(worn(259)));
    }
}
