fn fox_pen(kit: bool) -> Game {
    let mut g = Game::new(128);
    for (x, z) in [(6, 5), (8, 5), (7, 4), (7, 6)] {
        for y in 116..119 {
            g.world.set(x, y, z, Block::Stone);
        }
    }
    g.life.entity(
        [7.5, 116., 5.5],
        if kit {
            Body::Young(Creature::Fox)
        } else {
            Body::Creature(Creature::Fox)
        },
        10,
    );
    g
}

fn fox_mouth(g: &Game) -> Option<Stack> {
    let visible = g.life.visible(g.player.feet);
    let fox = visible
        .iter()
        .find(|e| {
            matches!(
                e.body,
                Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
            )
        })
        .unwrap();
    assert!(fox.health > 0);
    let view = g.life.village_view(g.player.feet, 42, &visible);
    assert!(view.valid());
    view.fox_item(fox.id)
}

fn fox_goods(g: &Game, item: Stack) -> usize {
    g.life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == item.id && s.meta == item.meta && e.health > 0 => {
                Some(usize::from(s.count))
            }
            _ => None,
        })
        .sum()
}

fn fox_cues(g: &Game) -> Vec<rustcraft_voxel::machines::DeviceEvent> {
    use rustcraft_voxel::machines::DeviceSound::{FoxSniff, FoxSpit};
    g.life
        .machines
        .audible_devices(g.life.time, g.player.feet)
        .filter(|e| matches!(e.sound, FoxSniff | FoxSpit))
        .collect()
}

#[test]
fn fox_sniffs_on_approach_but_not_for_an_unripe_bush() {
    use rustcraft_voxel::machines::{DeviceEvent, DeviceSound};
    for kit in [true, false] {
        for age in [0, 3] {
            let mut g = Game::new(128);
            g.player.sneaking = true;
            let body = if kit {
                Body::Young(Creature::Fox)
            } else {
                Body::Creature(Creature::Fox)
            };
            g.life.entity([5.5, 116., 5.5], body, 10);
            g.world.set(9, 115, 5, Block::Dirt);
            g.world.set(9, 116, 5, Block::sweet_berry_bush(age));
            g.wait(1);
            if age == 3 {
                assert!(g.life.entities[0].at[0] > 5.5);
                assert_eq!(
                    fox_cues(&g),
                    [DeviceEvent {
                        at: [5, 116, 5],
                        tick: g.life.time,
                        sound: DeviceSound::FoxSniff,
                    }]
                );
            } else {
                assert!(fox_cues(&g).is_empty());
            }
            g.reload();
            g.player.sneaking = true;
            g.wait(2);
            assert!(fox_cues(&g).is_empty());
        }
    }
}

#[test]
fn fox_kit_and_adult_take_only_one_and_change_a_tool_for_food() {
    use rustcraft_voxel::machines::{DeviceEvent, DeviceSound};
    for kit in [true, false] {
        let mut g = fox_pen(kit);
        let tool = last_bow(5, true, true);
        let at = [7.5, 116.1, 5.5];
        g.life.rules.mob_griefing = false;
        g.life.drop_stack(at, tool);
        g.wait(18);
        g.reload();
        assert_eq!(fox_mouth(&g), None);
        assert_eq!(fox_goods(&g, tool), 1);
        g.life.rules.mob_griefing = true;
        g.wait(1);
        assert!(fox_cues(&g).is_empty());
        g.reload();
        assert_eq!(fox_mouth(&g), Some(tool));
        assert_eq!(fox_goods(&g, tool), 0);
        g.life.drop_stack(at, Stack::one(388));
        g.wait(16);
        assert_eq!(fox_mouth(&g), Some(tool));
        g.life.drop_stack(at, stack(260, 3).unwrap());
        g.wait(9);
        assert_eq!(fox_mouth(&g), Some(tool));
        assert!(fox_cues(&g).is_empty());
        g.wait(1);
        assert_eq!(
            fox_cues(&g),
            [DeviceEvent {
                at: [7, 116, 5],
                tick: g.life.time,
                sound: DeviceSound::FoxSpit,
            }]
        );
        g.reload();
        assert!(fox_cues(&g).is_empty());
        g.wait(6);
        g.reload();
        assert_eq!(fox_mouth(&g), Some(Stack::one(260)));
        assert_eq!(fox_goods(&g, Stack::one(260)), 2);
        assert_eq!(fox_goods(&g, Stack::one(388)), 1);
        assert_eq!(fox_goods(&g, tool), 1);
        g.life.drop_stack(at, Stack::one(297));
        g.wait(16);
        assert_eq!(fox_mouth(&g), Some(Stack::one(260)));
        assert_eq!(fox_goods(&g, Stack::one(297)), 1);
    }
}

#[test]
fn fox_holds_the_empty_container_until_another_meal_displaces_it() {
    for (id, container) in [(282, 281), (620, 374)] {
        let mut g = fox_pen(false);
        let meal = Stack::one(id);
        let empty = Stack::one(container);
        g.life.drop_stack([7.5, 116.1, 5.5], meal);
        g.wait(9);
        assert_eq!(fox_mouth(&g), None);
        g.wait(1);
        assert_eq!(fox_mouth(&g), Some(meal));
        g.wait(300);
        g.reload();
        let apple = Stack::one(260);
        g.life.drop_stack([7.5, 116.1, 5.5], apple);
        g.wait(300);
        g.reload();
        assert_eq!(fox_mouth(&g), Some(meal));
        assert_eq!(fox_goods(&g, empty), 0);
        g.wait(1);
        g.reload();
        assert_eq!(fox_mouth(&g), Some(empty));
        assert_eq!(fox_goods(&g, empty), 0);
        assert_eq!(fox_goods(&g, apple), 1);
        if id == 620 {
            g.life.rules.mob_griefing = false;
            g.wait(15);
            g.reload();
            assert_eq!(fox_mouth(&g), Some(empty));
            assert_eq!(fox_goods(&g, empty), 0);
            g.life.rules.mob_griefing = true;
        }
        g.wait(1);
        g.reload();
        assert_eq!(fox_mouth(&g), Some(apple));
        assert_eq!(fox_goods(&g, empty), 1);
        assert_eq!(fox_goods(&g, apple), 0);
        g.wait(15);
        assert_eq!(fox_goods(&g, empty), 1);
    }
}

#[test]
fn fox_uses_a_held_totem_or_drops_the_actual_weapon_on_a_lethal_hit() {
    for kit in [false, true] {
        for protected in [false, true] {
            let mut g = fox_pen(kit);
            let item = if protected {
                Stack::one(705)
            } else {
                last_bow(4, true, true)
            };
            let id = g.life.entities[0].id;
            g.life.entities[0].health = 1;
            g.life.drop_stack([7.5, 116.1, 5.5], item);
            g.wait(11);
            g.reload();
            assert_eq!(fox_mouth(&g), Some(item));
            fox_hit(&mut g, id, kit);
            assert!(fox_cues(&g).is_empty());
            g.reload();
            let alive = |g: &Game| {
                g.life
                    .entities
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| e.health)
            };
            assert_eq!(
                alive(&g),
                protected.then_some(1),
                "kit={kit} protected={protected}"
            );
            if protected {
                assert_eq!(fox_mouth(&g), None);
            }
            assert_eq!(fox_goods(&g, item), usize::from(!protected));
            g.player.feet[2] = 11.5;
            g.wait(20);
            g.reload();
            assert_eq!(alive(&g).is_some(), protected);
            assert_eq!(fox_goods(&g, item), usize::from(!protected));
            assert_eq!(g.actor.journal.kills, if protected { 0 } else { 1 });
        }
    }
}

fn fox_hit(g: &mut Game, id: u64, kit: bool) {
    for y in 116..119 {
        g.world.set(7, y, 6, Block::Air);
    }
    let [x, y, z] = g.life.entities.iter().find(|e| e.id == id).unwrap().at;
    g.player.feet = [x, 116., 7.65];
    let height = if kit { 0.16 } else { 0.32 };
    g.player.pitch = (y + height - 116. - 1.62).atan2(7.65 - z);
    g.press(0, Command::Attack);
}

#[test]
fn fox_can_reload_immediately_after_losing_the_last_absorption_point() {
    for kit in [true, false] {
        for golden in [true, false] {
            let mut g = fox_pen(kit);
            let id = g.life.entities[0].id;
            g.life.drop_stack(
                [7.5, 116.1, 5.5],
                Stack::one(if golden { 322 } else { 260 }),
            );
            g.wait(611);
            assert_eq!(fox_mouth(&g), None);
            g.actor.pack.items.belt[0] = Some(Stack::one(276));
            g.wait(130);
            g.reload();
            g.wait(20);
            fox_hit(&mut g, id, kit);
            let hp = |g: &Game| g.life.entities.iter().find(|e| e.id == id).unwrap().health;
            let expected = if golden { 7 } else { 3 };
            assert_eq!(hp(&g), expected);
            g.reload();
            assert_eq!(hp(&g), expected);
            assert_eq!(fox_mouth(&g), None);
        }
    }
}
