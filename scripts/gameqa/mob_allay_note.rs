fn allay_chime(g: &mut Game, x: i32) {
    g.player.feet = [x as f32 + 0.5, 116., 8.5];
    g.player.pitch = -0.06;
    g.press(0, Command::Use);
    assert!(
        g.life
            .notes
            .iter()
            .any(|n| n.at == [x, 117, 6] && n.tick == g.life.time)
    );
}

fn allay_tune(g: &Game, id: u64) -> serde_json::Value {
    let data = serde_json::to_value(&g.life).unwrap();
    data["families"]["allays"][id.to_string()]["rhythm"].clone()
}

#[test]
fn allay_note_survives_an_out_of_order_reload_and_expires_before_the_next_call() {
    use rustcraft_voxel::ChunkPos;
    let mut g = Game::new(7);
    let item = Stack::one(1);
    let id = allay_offer(&mut g, item);
    let note = [16, 117, 6];
    for x in 12..=18 {
        for z in 4..=10 {
            g.world.set(x, 115, z, Block::Stone);
            for y in 116..=120 {
                g.world.set(x, y, z, Block::Air);
            }
        }
    }
    g.world.set(16, 117, 6, Block::NoteBlock);
    g.world.set(12, 117, 6, Block::NoteBlock);
    g.life.entities[0].at = [14.1, 117.14, 6.5];
    allay_chime(&mut g, 16);
    let rhythm = allay_tune(&g, id);
    assert_eq!(rhythm["pending"][0], serde_json::json!(note));
    assert_eq!(rhythm["pending"][2], 2);
    g.wait(1);
    g.player.feet = [12.5, 116., 8.5];
    g.reload();
    g.world.column(ChunkPos { x: 0, z: 0 });
    assert!(g.world.loaded(ChunkPos { x: 1, z: 0 }).is_none());
    g.wait(1);
    let focus = |g: &Game| allay_tune(g, id)["note"].clone();
    assert_eq!(focus(&g), serde_json::json!([note, 599]));
    assert_eq!(allay_view(&g, id), Some(item));
    g.world.column(ChunkPos { x: 1, z: 0 });
    allay_chime(&mut g, 12);
    g.wait(597);
    assert_eq!(focus(&g), serde_json::json!([note, 1]));
    g.reload();
    for x in 0..=1 {
        g.world.column(ChunkPos { x, z: 0 });
    }
    g.wait(1);
    assert_eq!(focus(&g), serde_json::json!([note, 0]));
    g.wait(1);
    assert!(focus(&g).is_null());
    g.life.entities[0].at = [14.75, 117.14, 6.5];
    allay_chime(&mut g, 12);
    g.wait(3);
    assert_eq!(focus(&g)[0], serde_json::json!([12, 117, 6]));
    assert_eq!(allay_view(&g, id), Some(item));
}

#[test]
fn allay_collection_does_not_load_an_intervening_delivery_column() {
    use rustcraft_voxel::ChunkPos;
    for item in [2, 1] {
        let mut g = Game::new(7);
        let id = allay_offer(&mut g, Stack::one(1));
        for x in 12..=38 {
            for z in 5..=9 {
                g.world.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    g.world.set(x, y, z, Block::Air);
                }
            }
        }
        g.world.set(16, 117, 6, Block::NoteBlock);
        g.life.entities[0].at = [14.1, 117.14, 6.5];
        // Play before the next world tick so the first delivery turn
        // falls on the same clock as its control after rejoining.
        g.player.feet = [16.5, 116., 8.5];
        g.player.pitch = -0.06;
        let target = placement::target(&mut g.world, &g.player, None);
        let aim = Aim {
            feet: g.player.feet,
            direction: g.player.forward().into(),
            slot: 0,
            hit: target.map(|t| t.hit),
            can_place: target.is_some_and(|t| t.clear_of(&g.player)),
        };
        g.life
            .act(&mut g.world, &mut g.actor, aim, false, Some(Command::Use));
        assert!(
            g.life
                .notes
                .iter()
                .any(|n| n.at == [16, 117, 6] && n.tick == g.life.time)
        );
        g.life.drop_stack([36.5, 117.1, 6.5], Stack::one(item));
        let mut v = serde_json::to_value(&g.life).unwrap();
        v["entities"][1]["age"] = 100.into();
        g.life = serde_json::from_value(v).unwrap();
        g.player.feet = [8.5, 116., 8.5];
        g.wait(1);
        g.reload();
        for x in [0, 2] {
            g.world.column(ChunkPos { x, z: 0 });
        }
        let gap = ChunkPos { x: 1, z: 0 };
        assert!(g.world.loaded(gap).is_none());
        for _ in 0..3 {
            g.wait(1);
            assert!(g.world.loaded(gap).is_none(), "item {item}");
            assert_eq!(
                allay_tune(&g, id)["note"][0],
                serde_json::json!([16, 117, 6])
            );
        }
    }
}
