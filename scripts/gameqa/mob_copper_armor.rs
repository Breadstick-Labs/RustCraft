#[test]
fn copper_plate_independent_loot_requires_a_credited_kill() {
    use rustcraft_survival::{Difficulty, life::ArmorMaterial};
    for (delay, credited, expected) in [
        (0, true, &[][..]),
        (2, true, &[726, 728][..]),
        (2, false, &[][..]),
    ] {
        let mut g = Game::new(25);
        g.actor.pack.items.belt[0] = stack(276, 1);
        g.life.time = 3_599_980 + delay;
        g.life.set_world_time(18_000);
        g.life.rules.difficulty = Difficulty::Hard;
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Zombie), 1);
        g.life.equip_raider(416, Creature::Zombie);
        g.reload();
        // Rejoining resets the hand clock. Allow a full sword swing on
        // the two fixed kill ticks, 3,600,001 and 3,600,003.
        g.wait(20);
        let e = &g.life.entities[0];
        assert!((0..4).all(|slot| e.kit.armor(slot) == ArmorMaterial::Copper));
        if credited {
            g.press(0, Command::Attack);
        } else {
            g.life.entities[0].health = 0;
            g.wait(1);
        }
        let check = |g: &Game| {
            assert_eq!(g.actor.journal.kills, u32::from(credited));
            let mut loot = Vec::new();
            for e in &g.life.entities {
                match e.body {
                    Body::Creature(Creature::Zombie) => panic!("zombie survived"),
                    Body::Drop(s) if (725..=728).contains(&s.id) => {
                        assert!(s.damage() > 0 && s.valid() && s.spells() != Default::default());
                        loot.push(s);
                    }
                    _ => {}
                }
            }
            loot.sort_by_key(|s| s.id);
            assert_eq!(loot.iter().map(|s| s.id).collect::<Vec<_>>(), expected);
            loot
        };
        let encounter = serde_json::to_value(&g.life.encounter).unwrap();
        let rewards = encounter["rewards"].as_array().unwrap();
        assert_eq!(rewards.len(), usize::from(credited));
        if credited {
            assert!((9..=17).contains(&rewards[0]["xp"].as_u64().unwrap()));
        }
        let loot = check(&g);
        g.reload();
        g.wait(1);
        assert_eq!(check(&g), loot);
    }
}

#[test]
fn copper_plate_repairs_with_ingots_and_takes_wear_on_contact() {
    use rustcraft_survival::stonecutting::Target;
    let worn = Stack {
        meta: 89 | (1 << 13),
        ..Stack::one(726)
    };
    for (material, seed, hit) in [(606, 1089, false), (605, 1089, true), (605, 1093, false)] {
        let mut g = Game::new(seed);
        g.world.set(10, 116, 8, Block::Anvil);
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        g.player.pitch = -0.5;
        g.actor.pack.items.belt[0] = Some(worn);
        g.actor.pack.items.belt[1] = stack(material, 1);
        g.actor.gear.levels = 20;
        g.press(3, Command::Use);
        g.press(3, Command::QuickMove(Slot::Belt(0)));
        g.press(3, Command::QuickMove(Slot::Belt(1)));
        if material == 606 {
            assert!(g.actor.workshop().is_none());
            g.press(3, Command::Close);
            g.reload();
            g.inventory(&[Some(worn), stack(material, 1)]);
            assert_eq!(g.actor.gear.levels, 20);
            continue;
        }
        let offer = g.actor.workshop().unwrap();
        assert_eq!(offer.levels, 1);
        g.press(3, offer.command(Target::Inventory));
        g.press(3, Command::Close);
        g.reload();
        let repaired = g.actor.pack.items.belt[0].unwrap();
        assert_eq!(
            (repaired.id, repaired.damage(), repaired.spells()),
            (726, 45, worn.spells())
        );
        g.inventory(&[Some(repaired)]);
        assert_eq!(g.actor.gear.levels, 19);
        g.press(3, Command::Inventory);
        g.press(3, Command::QuickMove(Slot::Belt(0)));
        g.press(3, Command::Close);
        g.reload();
        g.inventory(&[]);
        assert_eq!(g.actor.gear.armor[1], Some(repaired));
        assert_eq!(g.actor.gear.armor_points(), 4);
        g.life.set_world_time(15000);
        g.player.feet = [8.5, 116., 12.5];
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::Skeleton), 16);
        g.wait(22);
        assert!(
            g.life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
        );
        g.reload();
        assert_eq!(g.actor.vitals.health, 20);
        g.wait(4);
        assert_eq!(g.actor.vitals.health, if hit { 17 } else { 20 });
        assert_eq!(
            g.actor.gear.armor[1],
            Some(Stack {
                meta: repaired.meta + u64::from(hit),
                ..repaired
            })
        );
    }
}
