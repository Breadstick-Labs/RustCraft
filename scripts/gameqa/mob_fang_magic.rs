#[test]
fn fang_magic_spares_the_last_fraction_of_a_heart() {
    use rustcraft_survival::life::Spell;

    for covered in [true, false] {
        let mut g = Game::new(64);
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::Evoker), 24);
        let caster = g.life.entities[0].id;
        // Eight Vexes nearby force the caster to choose fangs.
        for _ in 0..8 {
            g.life
                .entity([0.5, 116., 2.5], Body::Creature(Creature::Vex), 14);
        }
        let mark = [8.5, 116., 3.75];
        g.life.entity(mark, Body::Creature(Creature::Witch), 1);
        let witch = g.life.entities.last().unwrap().id;
        g.life.entity(mark, Body::Creature(Creature::Cow), 10);
        let cow = g.life.entities.last().unwrap().id;
        g.world.set(8, 116, 5, Block::Stone);
        g.world.set(9, 116, 5, Block::Stone);
        g.actor.pack.items.belt[0] = stack(1, 1);
        g.player.pitch = -0.204;
        g.player.yaw = if covered { 0. } else { (1.0_f32 / 3.).atan() };
        g.wait(17);
        let spell = g
            .life
            .visible(g.player.feet)
            .into_iter()
            .find(|e| e.id == caster)
            .unwrap()
            .spell();
        assert_eq!(spell, Some(Spell::Fangs));
        // Block the cast on its last windup tick or place the same stone beside it.
        let x = if covered { 8 } else { 9 };
        assert_eq!(g.press(0, Command::Use).changed, Some([x, 117, 5]));
        g.reload();
        g.wait(8);
        let hp = |g: &Game, id| {
            g.life
                .entities
                .iter()
                .find(|e| e.id == id)
                .map_or(0, |e| e.health)
        };
        assert_eq!((hp(&g, witch), hp(&g, cow)), (1, 10));
        g.reload();
        g.wait(1);
        g.reload();
        assert_eq!(hp(&g, cow), if covered { 10 } else { 4 });
        assert_eq!(hp(&g, witch), 1);
        let saved = serde_json::to_value(&g.life).unwrap();
        let fraction = &saved["alchemy"][1]["witch_damage"][witch.to_string()];
        assert_eq!(fraction.as_u64(), (!covered).then_some(90));
    }
}
