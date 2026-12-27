fn allay_view(g: &Game, id: u64) -> Option<Stack> {
    let v = g.life.visible(g.player.feet);
    let view = g.life.village_view(g.player.feet, g.actor.owner, &v);
    assert!(view.valid());
    view.allay_item(id)
}

fn allay_offer(g: &mut Game, item: Stack) -> u64 {
    g.life
        .entity([8.5, 117., 6.5], Body::Creature(Creature::Allay), 20);
    let id = g.life.entities[0].id;
    g.actor.pack.items.belt[0] = Some(item);
    g.player.pitch = -0.15;
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], None);
    assert_eq!(allay_view(g, id), Some(item));
    id
}

#[test]
fn allay_spends_only_the_held_totem_on_the_first_lethal_guest_hit() {
    for protect in [false, true] {
        let mut g = Game::new(7);
        let charm = if protect {
            Stack::one(705)
        } else {
            Stack {
                meta: 29,
                ..Stack::one(257)
            }
        };
        let id = allay_offer(&mut g, charm);
        g.life.entities[0].health = 1;
        let hit = |g: &mut Game| {
            let [x, y, z] = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
            g.player.feet = [x, 116., z + 2.];
            g.player.pitch = (y + 0.3 - 116. - 1.62).atan2(2.);
            g.press(0, Command::Attack);
        };
        g.reload();
        hit(&mut g);
        assert_eq!(allay_view(&g, id), Some(charm));
        assert_eq!(g.life.entities[0].health, 1);
        g.reload();
        g.actor = Explorer::default();
        g.actor.owner = 99;
        hit(&mut g);
        g.reload();
        assert_eq!(allay_view(&g, id), None);
        assert_eq!(
            g.life
                .entities
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.health),
            protect.then_some(1)
        );
        assert_eq!(g.actor.journal.kills, u32::from(!protect));
        let drops = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==charm))
                .count()
        };
        assert_eq!(drops(&g), usize::from(!protect));
        g.player.feet[2] = 11.5;
        g.wait(20);
        g.reload();
        assert_eq!(drops(&g), usize::from(!protect));
    }
}

#[test]
fn allay_heals_on_the_tenth_nearby_turn_after_a_distant_save() {
    for away in [0, 1, 10, 91] {
        let mut g = Game::new(7);
        let sample = Stack::one(388);
        let id = allay_offer(&mut g, sample);
        g.life.entities[0].health = 17;
        g.wait(7);
        let home = g.player.feet;
        g.player.feet = [384.5, 116., 0.5];
        g.wait(away);
        g.reload();
        g.player.feet = home;
        g.world.column(rustcraft_voxel::ChunkPos { x: 0, z: 0 });
        for turn in 9..=30 {
            g.wait(1);
            assert_eq!(
                g.life.entities.iter().find(|e| e.id == id).unwrap().health,
                17 + turn / 10,
                "away {away} active turn {turn}"
            );
            assert_eq!(allay_view(&g, id), Some(sample));
        }
    }
}
#[test]
fn allay_waits_for_its_own_column_even_with_two_observers_nearby() {
    use rustcraft_voxel::ChunkPos;
    let mut g = Game::new(11);
    let at = [19.5, 117., 6.5];
    let q = ChunkPos { x: 1, z: 0 };
    g.life.entity(at, Body::Creature(Creature::Allay), 17);
    g.world.unload(q);
    assert!(g.world.loaded(q).is_none());
    for step in 0..10 {
        activation_pair(&mut g, step % 2 == 0);
        assert_eq!(g.life.entities[0].health, 17);
        assert_eq!(g.life.entities[0].at, at);
        assert!(g.world.loaded(q).is_none());
    }
    g.world.column(q);
    for step in 0..9 {
        activation_pair(&mut g, step % 2 == 0);
        assert_eq!(g.life.entities[0].health, 17);
    }
    activation_pair(&mut g, false);
    assert_eq!(g.life.entities[0].health, 18);
}

#[test]
fn allay_passengers_heal_without_leaving_the_cart_or_spending_their_sample() {
    use rustcraft_voxel::{ChunkPos, vehicles::VehicleKind};
    for riding in [false, true] {
        let mut g = Game::new(7);
        let sample = Stack::one(705);
        let id = allay_offer(&mut g, sample);
        for z in 4..10 {
            g.world.set(8, 116, z, Block::Rail);
        }
        g.life.entities[0].health = 17;
        g.life.entities[0].at = if riding {
            g.life
                .fleet
                .launch(&mut g.world, VehicleKind::Cart, [8, 116, 6], [0., 0., 1.])
                .unwrap();
            g.life.fleet.views().next().unwrap().at
        } else {
            [8.5, 116.14, 6.5]
        };
        for turn in 2..=20 {
            activation_pair(&mut g, turn % 2 == 0);
            if turn == 8 {
                g.reload();
                g.world.column(ChunkPos { x: 0, z: 0 });
            }
            assert_eq!(
                g.life.entities[0].health,
                17 + turn / 10,
                "riding {riding}, turn {turn}"
            );
            assert_eq!(allay_view(&g, id), Some(sample));
            if [2, 8, 10, 20].contains(&turn) {
                let seat =
                    serde_json::to_value(&g.life).unwrap()["passengers"][id.to_string()].as_u64();
                assert_eq!(seat.is_some(), riding);
                if riding {
                    let [x, _, z] = g.life.entities[0].at;
                    assert_eq!([x, z], [8.5, 6.5]);
                }
            }
        }
    }
}
