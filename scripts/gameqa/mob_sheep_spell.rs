#[test]
fn evoker_sheep_spells_check_protection_when_the_cast_begins() {
    use rustcraft_survival::{life::Spell, progress::Mode};
    for lamb in [false, true] {
        for (color, allowed, after) in [
            (11, false, false),
            (11, true, true),
            (11, true, false),
            (11, false, true),
            (3, true, true),
        ] {
            let mut g = Game::new(39);
            g.actor.mode = Mode::Creative;
            g.life.rules.mob_griefing = allowed;
            let at = [8.5, 116., 6.5];
            g.life.entity(at, Body::Creature(Creature::Evoker), 24);
            let sheep = if lamb {
                Body::Young(Creature::Sheep)
            } else {
                Body::Creature(Creature::Sheep)
            };
            g.life.entity([7.5, 116., 6.5], sheep, 8);
            g.life.entities[1].fleece = color;
            let casting = |g: &Game| {
                g.life
                    .visible(at)
                    .iter()
                    .any(|e| e.spell() == Some(Spell::Dye))
            };
            g.wait(20);
            let began = allowed && color == 11;
            assert_eq!(casting(&g), began);
            g.life.rules.mob_griefing = after;
            g.reload();
            g.world.get(8, 116, 6);
            assert_eq!(g.life.rules.mob_griefing, after);
            g.wait(19);
            assert_eq!(casting(&g), began || (after && color == 11));
            assert_eq!(g.life.entities[1].fleece & 15, color);
            g.wait(1);
            assert_eq!(
                g.life.entities[1].fleece & 15,
                if began { 14 } else { color }
            );
            if !allowed && after && color == 11 {
                g.wait(19);
                assert_eq!(g.life.entities[1].fleece & 15, color);
                g.wait(1);
            }
            g.reload();
            let changed = color == 11 && (allowed || after);
            assert_eq!(
                g.life.entities[1].fleece & 15,
                if changed { 14 } else { color }
            );
        }
    }
}
