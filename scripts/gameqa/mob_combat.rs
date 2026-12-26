// The same live fuse can be left behind or forced to finish. Its
// snapshot must retain both progress and the cause of ignition.
#[test]
fn creeper_retreat_after_ignition() {
    use rustcraft_survival::life::MobSignal;
    for ignite in [false, true] {
        let mut g = Game::new(3905553);
        g.life.set_world_time(18000);
        g.life
            .entity([8.5, 116., 5.75], Body::Creature(Creature::Creeper), 20);
        let id = g.life.entities[0].id;
        let fuse = |g: &Game| {
            g.life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .map(|e| e.mob_signal())
        };
        g.player.pitch = -0.21;
        g.actor.pack.items.belt[0] = stack(259, 1);
        g.wait(6);
        assert_eq!(fuse(&g), Some(MobSignal::Fuse(5)));
        if ignite {
            for wear in 1..=2 {
                g.press(0, Command::Use);
                assert_eq!(g.actor.pack.items.belt[0].unwrap().damage(), wear);
            }
        } else {
            g.wait(2);
        }
        assert_eq!(fuse(&g), Some(MobSignal::Fuse(7)));
        g.reload();
        g.player.feet[2] = 13.;
        g.wait(1);
        // The already committed tick finishes before the retreat can
        // reverse the natural fuse. An igniter overrides that reversal.
        assert_eq!(fuse(&g), Some(MobSignal::Fuse(8)));
        g.wait(1);
        assert_eq!(fuse(&g), Some(MobSignal::Fuse(if ignite { 9 } else { 7 })));
        g.wait(20);
        if ignite {
            assert_eq!(fuse(&g), Some(MobSignal::Fuse(29)));
        }
        assert_eq!(g.actor.vitals.health, 20);
        g.reload();
        g.wait(1);
        assert_eq!(g.life.entities.iter().any(|e| e.id == id), !ignite);
        g.reload();
        g.wait(1);
        assert_eq!(g.actor.vitals.health, 20);
        assert_eq!(
            g.actor.pack.items.belt[0].unwrap().damage(),
            if ignite { 2 } else { 0 }
        );
        assert_eq!(g.life.entities.iter().any(|e| e.id == id), !ignite);
    }
}

#[test]
fn shield_facing_during_creeper_blast() {
    for facing in [true, false] {
        let mut g = Game::new(37);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.actor.pack.items.belt[0] = stack(700, 1);
        g.life
            .entity([8.5, 116., 5.75], Body::Creature(Creature::Creeper), 20);
        let id = g.life.entities[0].id;
        g.wait(19);
        g.reload();
        g.player.yaw = if facing { 0. } else { std::f32::consts::PI };
        g.press(0, Command::Use);
        g.wait(10);
        assert_eq!(g.actor.vitals.health, 20);
        assert_eq!(g.actor.pack.items.belt[0], stack(700, 1));
        g.wait(1);
        assert!(!g.life.entities.iter().any(|e| e.id == id));
        assert_eq!(g.actor.vitals.health, if facing { 20 } else { 2 });
        assert_eq!(
            g.actor.pack.items.belt[0].unwrap().damage(),
            if facing { 19 } else { 0 }
        );
        let hp = g.actor.vitals.health;
        g.reload();
        g.wait(1);
        assert_eq!(g.actor.vitals.health, hp);
    }
}

#[test]
fn lethal_contact_and_rescue() {
    const TOTEM: u16 = 705;
    for (selected, offhand) in [(true, true), (false, true), (true, false), (false, false)] {
        let mut g = Game::new(37);
        g.life.rules.difficulty = rustcraft_survival::Difficulty::Normal;
        g.actor.vitals.health = 4;
        g.actor.pack.items.belt[2] = stack(TOTEM, 1);
        g.actor.pack.items.belt[5] = stack(TOTEM, 1);
        g.actor.pack.items.bag[0] = stack(TOTEM, 1);
        g.life
            .entity([8.5, 116., 5.75], Body::Creature(Creature::Creeper), 20);
        if offhand {
            g.press(0, Command::Inventory);
            g.press(0, Command::Click(Slot::Belt(2), false));
            g.press(0, Command::Click(Slot::Offhand, false));
            g.press(0, Command::Close);
            assert_eq!(g.actor.gear.offhand, stack(TOTEM, 1));
            assert!(g.actor.pack.cursor.is_none());
            assert!(g.actor.pack.items.belt[2].is_none());
        }
        g.wait(30 - g.life.time);
        g.reload();
        assert_eq!(g.actor.vitals.health, 4);
        assert!(!g.actor.journal.used.contains_key(&TOTEM));
        // Only the input for the contact tick selects this hand.
        g.player.slot = if selected { 5 } else { 0 };
        g.wait(1);
        if !selected && !offhand {
            assert_eq!(g.actor.vitals.health, 0);
            assert!(!g.actor.journal.used.contains_key(&TOTEM));
            continue;
        }
        // The avatar ticks Regeneration II immediately after the rescue.
        assert_eq!(g.actor.vitals.health, 2);
        assert_eq!(g.actor.gear.absorption(), 8);
        assert_eq!(g.actor.journal.used[&TOTEM], 1);
        assert_eq!(g.actor.gear.active(Effect::Regeneration), Some(1));
        assert_eq!(g.actor.gear.active(Effect::FireResistance), Some(0));
        let ticks = g.actor.gear.absorption_ticks();
        g.reload();
        g.wait(3);
        assert_eq!(g.actor.journal.used[&TOTEM], 1);
        assert_eq!(g.actor.gear.absorption_ticks(), ticks - 3);
        assert_eq!(g.actor.gear.offhand.is_some(), selected && offhand);
        assert_eq!(g.actor.pack.items.belt[5].is_some(), !selected);
        assert_eq!(g.actor.pack.items.bag[0], stack(TOTEM, 1));
    }
}
