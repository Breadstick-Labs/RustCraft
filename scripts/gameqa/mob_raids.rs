// These checks run through the same input, targeting and checkpoint helpers
// as the farm journeys. The actors, storm, initial supplies and terrain are fixtures.
fn raid_tag(g: &mut Game, text: &str) -> u64 {
    use rustcraft_survival::stonecutting::Target;
    let id = g.life.entities[0].id;
    g.world.set(10, 116, 8, Block::Anvil);
    g.actor.pack.items.belt[0] = stack(421, 1);
    g.actor.gear.levels = 1;
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    g.press(0, Command::Use);
    g.press(0, Command::MoveStack(Slot::Belt(0), Slot::Grid(0)));
    let offer = g.actor.tag_offer(text).unwrap();
    assert!(offer.affordable);
    g.press(0, offer.command(Target::Slot(Slot::Belt(0))));
    g.press(0, Command::Close);
    g.player.yaw = 0.;
    g.player.pitch = -0.3;
    assert_eq!(g.life.name_for(id), None);
    g.press(0, Command::Use);
    assert_eq!(g.life.name_for(id), Some(text));
    id
}

#[test]
fn johnny_tag_and_protected_child() {
    use rustcraft_survival::progress::Mode;
    for (name, attacks) in [("johnny", false), ("Johnny", true)] {
        let mut g = Game::new(39);
        // The tagger is never a combat target.
        g.actor.mode = Mode::Creative;
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Vindicator), 24);
        g.life
            .entity([9.1, 116., 6.5], Body::Young(Creature::Villager), 20);
        g.life
            .entity([7.25, 116., 6.5], Body::Creature(Creature::Cow), 10);
        let id = raid_tag(&mut g, name);
        let child = g.life.entities[1].id;
        let cow = g.life.entities[2].id;
        let hp = |g: &Game, id| {
            g.life
                .entities
                .iter()
                .find(|e| e.id == id)
                .map_or(0, |e| e.health)
        };
        assert_eq!((hp(&g, child), hp(&g, cow)), (20, 10));
        g.reload();
        assert_eq!(g.life.name_for(id), Some(name));
        // The child flees during tagging. It must still be the nearest target.
        let at = |id| g.life.entities.iter().find(|e| e.id == id).unwrap().at;
        let distance = |to| {
            at(id)
                .into_iter()
                .zip(at(to))
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f32>()
        };
        assert!(distance(child) < distance(cow));
        g.wait(1);
        assert_eq!(hp(&g, child), 20);
        let wounded = if attacks { 0 } else { 10 };
        assert_eq!(hp(&g, cow), wounded);
        g.reload();
        assert_eq!((hp(&g, child), hp(&g, cow)), (20, wounded));
    }
}

#[test]
fn lightning_and_the_named_villager() {
    use rustcraft_survival::environment::Lightning;
    for enabled in [false, true] {
        let mut g = Game::new(39);
        g.life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
        let id = raid_tag(&mut g, "Storm");
        assert_eq!(g.actor.gear.levels, 0);
        g.inventory(&[]);
        g.life.rules.spawn_monsters = enabled;
        g.reload();
        let resident = |g: &Game| {
            let mut matches = g.life.entities.iter().filter(|e| e.id == id);
            let e = matches.next().unwrap();
            assert!(matches.next().is_none());
            assert_eq!(g.life.name_for(id), Some("Storm"));
            let Body::Creature(kind) = e.body else {
                panic!("missing resident")
            };
            (kind, e.health)
        };
        assert_eq!(resident(&g), (Creature::Villager, 20));
        g.life.environment.lightning = Some(Lightning {
            at: [8, 116, 6],
            tick: g.life.time + 1,
        });
        g.wait(1);
        let expected = if enabled {
            (Creature::Witch, 26)
        } else {
            (Creature::Villager, 15)
        };
        assert_eq!(resident(&g), expected);
        g.reload();
        assert_eq!(resident(&g), expected);
        g.inventory(&[]);
    }
}

#[test]
fn evoker_call_and_cover() {
    use rustcraft_survival::life::Spell;
    for covered in [false, true] {
        let mut g = Game::new(64);
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::Evoker), 24);
        let id = g.life.entities[0].id;
        g.world.set(8, 116, 5, Block::Stone);
        g.world.set(9, 116, 5, Block::Stone);
        let summons = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Vex)))
                .map(|e| (e.id, e.health))
                .collect::<Vec<_>>()
        };
        let spell = |g: &Game| {
            g.life
                .visible(g.player.feet)
                .into_iter()
                .find(|e| e.id == id)
                .unwrap()
                .spell()
        };
        // Place the final block either in the line of sight or just beside it.
        let x = if covered { 8 } else { 9 };
        g.actor.pack.items.belt[0] = stack(1, 1);
        g.player.pitch = -0.204;
        g.player.yaw = if covered { 0. } else { (1.0_f32 / 3.).atan() };
        g.wait(17);
        assert_eq!(spell(&g), Some(Spell::Summon));
        assert_eq!(g.press(0, Command::Use).changed, Some([x, 117, 5]));
        assert_eq!(spell(&g), Some(Spell::Summon));
        assert!(summons(&g).is_empty());
        g.inventory(&[]);
        g.reload();
        assert_eq!(g.world.get(x, 117, 5), Block::Stone);
        g.wait(1);
        assert_eq!(spell(&g), (!covered).then_some(Spell::Summon));
        let batch = summons(&g);
        assert_eq!(batch.len(), if covered { 0 } else { 3 });
        assert!(batch.iter().all(|&(_, hp)| hp == 14));
        g.reload();
        g.wait(1);
        assert_eq!(summons(&g), batch);
    }
}
