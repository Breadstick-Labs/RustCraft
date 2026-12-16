use super::*;
use Creature::{Chicken, Cow, Pig};

#[test]
fn only_local_rain_extinguishes_an_animal_before_the_damage_pulse() {
    use crate::environment::Weather::*;
    use rustcraft_voxel::Generator::*;
    for (generator, x, z, site) in [
        (Uplands, 0, 0, "plains"),
        (Uplands, -62, 0, "desert"),
        (Uplands, 0, -62, "bluffs"),
        (Uplands, -217, 31, "peaks"),
        (Nether, 0, 0, "nether"),
        (End, 0, 0, "end"),
    ] {
        let mut w = World::with_generator(79, generator);
        for (kind, young, head) in [
            (Chicken, false, 1),
            (Cow, false, 2),
            (Cow, true, 1),
            (Pig, false, 2),
        ] {
            for roof in [false, true] {
                for sky in [Clear, Rain, Thunder] {
                    for checkpoint in [false, true] {
                        let mut life = Life::default();
                        life.rules.spawn_animals = false;
                        life.rules.spawn_monsters = false;
                        life.tick(&mut w, &[]);
                        life.environment.weather = sky;
                        life.time = 19;
                        for y in 116..128 {
                            w.set(x, y, z, Block::Air);
                        }
                        w.set(x, 115, z, Block::Stone);
                        if roof {
                            w.set(x, 116 + head, z, Block::Glass);
                        }
                        let at = [x as f32 + 0.5, 116., z as f32 + 0.5];
                        life.entity(
                            at,
                            if young {
                                Body::Young(kind)
                            } else {
                                Body::Creature(kind)
                            },
                            4,
                        );
                        let id = life.next_id;
                        life.burning.insert(id, 79);
                        if checkpoint {
                            life = reload(&life);
                        }
                        life.tick(&mut w, &[[at[0] + 3., 116., at[2]]]);
                        let rain = site == "plains" && !roof && sky != Clear;
                        assert_eq!(life.burning.contains_key(&id), !rain);
                        let health = life.entities.iter().find(|e| e.id == id).unwrap().health;
                        assert_eq!(health, if rain { 4 } else { 3 });
                        let animal = if young {
                            "Calf".to_owned()
                        } else {
                            format!("{kind:?}")
                        };
                        record(
                            "climate_pen",
                            format!("{site}/{sky:?}/{roof}/{animal}/{checkpoint}"),
                            json!({"burning":life.burning.contains_key(&id),"health":health}),
                        );
                    }
                }
            }
        }
    }
}
