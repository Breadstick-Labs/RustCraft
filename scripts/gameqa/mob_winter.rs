// A mature region makes the equipment roll deterministic. Advance time
// through Game after setup so hand selection, AI and combat share a clock.
fn winter_zombie(seed: u64) -> Game {
    let mut g = Game::new(73);
    g.life.time = 3_600_000;
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
    g.life.set_world_time(17999);
    g.life
        .entity([8.5, 116., 5.5], Body::Creature(Creature::Zombie), 20);
    g.life.equip_raider(seed, Creature::Zombie);
    g
}

fn snow_pen(g: &mut Game) {
    // Keep the upper block accessible to the bucket, and prevent climbing.
    for (x, z) in [(8, 4), (7, 5), (9, 5), (8, 6)] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(8, 118, 5, Block::Stone);
    g.world.set(8, 117, 5, Block::PowderSnow);
}

fn saved_equipment(g: &Game, id: u64, slot: usize) -> Option<Stack> {
    let save = serde_json::to_value(&g.life).unwrap();
    serde_json::from_value(save["recovery"]["scavengers"][id.to_string()]["items"][slot].clone())
        .unwrap()
}

fn winter_body(g: &Game, id: u64) -> Body {
    g.life.entities.iter().find(|e| e.id == id).unwrap().body
}

fn winter_checkpoint(g: &mut Game) {
    use rustcraft_survival::travel::Dimension;
    g.reload();
    Life::check_custody(
        [(Dimension::Overworld, &g.life)].into_iter(),
        [&g.actor].into_iter(),
    )
    .unwrap();
}

#[test]
fn scavenger_to_frostbite() {
    for scoop in [false, true] {
        let mut g = winter_zombie(17);
        let id = g.life.entities[0].id;
        let worn = saved_equipment(&g, id, 1).unwrap();
        assert_ne!(worn.spells().0, 0);
        snow_pen(&mut g);
        g.actor.pack.items.belt[0] = stack(325, 1);
        g.wait(439);
        winter_checkpoint(&mut g);
        g.player.pitch = 0.03;
        if scoop {
            assert_eq!(g.press(0, Command::Use).changed, Some([8, 117, 5]));
            assert_eq!(g.actor.pack.items.belt[0], stack(652, 1));
        } else {
            g.wait(1);
        }
        assert!(matches!(
            winter_body(&g, id),
            Body::Creature(Creature::Zombie)
        ));
        winter_checkpoint(&mut g);
        g.wait(1);
        winter_checkpoint(&mut g);
        let expected = if scoop {
            Creature::Zombie
        } else {
            Creature::Frostbite
        };
        assert!(matches!(winter_body(&g,id),Body::Creature(k) if k==expected));
        assert_eq!(saved_equipment(&g, id, 1), Some(worn));
    }
}

#[test]
fn tossed_tool_returns_after_freezing() {
    for (seed, collects) in [(1, false), (2, true)] {
        let mut g = winter_zombie(seed);
        let id = g.life.entities[0].id;
        let item = Stack {
            meta: 133,
            ..Stack::one(666)
        };
        let visible = |g: &Game| {
            g.life
                .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet))
                .equipment_for(id)
                .0
        };
        assert_eq!(visible(&g), 0);
        let drops = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==item))
                .count()
        };
        g.actor.pack.items.belt[0] = Some(item);
        g.actor.pack.items.belt[1] = stack(663, 1);
        snow_pen(&mut g);
        g.player.feet[2] = 7.7;
        g.press(0, Command::Toss);
        assert_eq!(g.actor.pack.items.belt[0], None);
        assert_eq!(drops(&g), 1);
        g.player.feet[2] = 8.2;
        g.wait(49);
        winter_checkpoint(&mut g);
        assert_eq!(saved_equipment(&g, id, 0), collects.then_some(item));
        assert_eq!(visible(&g), if collects { 666 } else { 0 });
        assert_eq!(drops(&g), usize::from(!collects));
        g.wait(391);
        winter_checkpoint(&mut g);
        assert!(matches!(
            winter_body(&g, id),
            Body::Creature(Creature::Frostbite)
        ));
        assert_eq!(saved_equipment(&g, id, 0), collects.then_some(item));
        assert_eq!(visible(&g), if collects { 666 } else { 0 });
        assert_eq!(drops(&g), usize::from(!collects));
        g.player.pitch = -0.1;
        g.player.slot = 1;
        g.wait(12); // Equip the sword and recharge.
        // At 24 health three 8-point strikes fall just short after armor.
        let hp = |g: &Game| {
            g.life
                .entities
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.health)
        };
        assert_eq!(hp(&g), Some(24));
        for expected in [Some(17), Some(9), Some(1), None] {
            g.press(1, Command::Attack);
            assert_eq!(hp(&g), expected);
            g.wait(14);
        }
        winter_checkpoint(&mut g);
        assert!(!g.life.entities.iter().any(|e| e.id == id));
        assert_eq!(saved_equipment(&g, id, 0), None);
        assert_eq!(visible(&g), 0);
        assert_eq!(drops(&g), 1);
        assert_eq!(g.actor.pack.items.belt[0], None);
    }
}

#[test]
fn sharpness_on_a_charging_zombie() {
    for (guard, restart) in [(false, true), (true, false), (true, true)] {
        let mut g = winter_zombie(805);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.player.feet[2] = 12.5;
        g.actor.pack.items.belt[0] = stack(700, 1);
        g.wait(29);
        g.reload();
        if guard {
            g.press(0, Command::Use);
        } else {
            g.wait(1);
        }
        g.wait(19);
        assert_eq!(g.actor.vitals.health, 20);
        assert_eq!(g.actor.pack.items.belt[0], stack(700, 1));
        // A checkpoint keeps the charging mob but releases held input.
        if restart {
            g.reload();
        }
        g.wait(1);
        let shield = g.actor.pack.items.belt[0].unwrap();
        assert_eq!(
            (g.actor.vitals.health, shield.damage()),
            if guard && !restart { (20, 7) } else { (14, 0) }
        );
    }
}
