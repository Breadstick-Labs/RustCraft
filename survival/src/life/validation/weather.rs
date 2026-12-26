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

// Cast through real Use, then keep the float and the original deadline
// through a checkpoint and a roof edit.
#[test]
fn the_float_reads_weather_at_cast_and_after_a_missed_bite() {
    use crate::environment::Weather;
    use Block::{Air, Glass, Ice, Leaves, Stone, Water};

    fn cast(w: &mut World, aim: Aim, t: u64, sky: Weather) -> (Life, u64) {
        let mut life = Life::default();
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        life.tick(w, &[]);
        life.environment.weather = sky;
        life.time = t;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(crate::Stack::one(346));
        life.act(w, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(actor.journal.used.get(&346), Some(&1));
        (life, actor.owner)
    }
    for (x, z, site) in [
        (0, 0, "plains"),
        (-62, 0, "desert"),
        (0, -62, "bluffs"),
        (-217, 31, "peaks"),
    ] {
        let mut w = World::with_generator(79, Generator::Trials);
        let aim = Aim {
            feet: [x as f32 + 0.5, 116., z as f32 + 0.5],
            direction: [0., -1., 0.],
            ..AIM
        };
        w.set(x, 114, z, Stone);
        w.set(x, 115, z, Water);
        for y in 116..128 {
            w.set(x, y, z, Air);
        }
        let normal = |w: &mut World, t| {
            w.set(x, 120, z, Air);
            let (life, id) = cast(w, aim, t, Weather::Clear);
            let ticks = life.furnishings.lines[&id].nibble - t;
            assert!((120..=680).contains(&ticks));
            ticks
        };
        let open = normal(&mut w, 1);
        for sky in [Weather::Clear, Weather::Rain, Weather::Thunder] {
            let expected = |cover, base: u64| match cover {
                Stone | Leaves | Ice => base * 2,
                Air if site == "plains" && sky != Weather::Clear => (base * 4).div_ceil(5),
                _ => base,
            };
            for cover in [Air, Glass, Leaves, Ice, Stone] {
                for change in [false, true] {
                    let key = format!("{site}/{sky:?}/{cover:?}/{change}");
                    w.set(x, 120, z, cover);
                    let (mut life, owner) = cast(&mut w, aim, 1, sky);
                    let float = life.furnishings.lines[&owner];
                    let wait = float.nibble - float.cast;
                    assert_eq!(wait, expected(cover, open), "{key}");
                    let next = match (change, cover) {
                        (false, _) => cover,
                        (true, Air) => Stone,
                        _ => Air,
                    };
                    let window = float.reel_window();
                    assert!((20..=40).contains(&window));
                    let second_open = normal(&mut w, float.nibble + window);
                    w.set(x, 120, z, next);
                    life = reload(&life);
                    life.time = float.nibble - 2;
                    let mut active = Vec::new();
                    for offset in -1..=window as i64 {
                        life.tick(&mut w, &[]);
                        let line = life.furnishings.lines[&owner];
                        if offset < window as i64 {
                            assert_eq!(line.nibble, float.nibble, "{key}");
                        }
                        if line.biting(life.time) {
                            active.push(offset);
                        }
                    }
                    let again = life.furnishings.lines[&owner].nibble - life.time;
                    assert_eq!(again, expected(next, second_open), "{key} retry");
                    assert_eq!(active, (0..window as i64).collect::<Vec<_>>());
                    record(
                        "fishing_wait",
                        key,
                        json!({
                            "open":open,"wait":wait,"active":active,"next":format!("{next:?}"),
                            "retry_open":second_open,"retry":again,
                            "wait_percent": (100*wait+open/2)/open,
                            "retry_percent": (100*again+second_open/2)/second_open,
                        }),
                    );
                }
            }
        }
    }
}

#[test]
fn the_float_gets_its_own_rain_check_away_from_the_person_casting() {
    use crate::environment::Weather;
    let mut w = World::new(79);
    w.set(0, 114, 0, Block::Stone);
    w.set(0, 115, 0, Block::Water);
    let aim = Aim {
        feet: [-2.5, 116., 0.5],
        direction: [0.85, -0.52, 0.],
        ..AIM
    };
    for shade in [-3, 0] {
        for x in [-3, 0] {
            w.set(
                x,
                120,
                0,
                if x == shade { Block::Glass } else { Block::Air },
            );
        }
        let mut life = Life {
            time: 1,
            ..Life::default()
        };
        life.environment.weather = Weather::Rain;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(crate::Stack::one(346));
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        let line = life.furnishings.lines[&actor.owner];
        assert_eq!(line.float.map(|x| x.floor() as i32), [0, 115, 0]);
        assert_eq!(line.nibble - line.cast, if shade == 0 { 174 } else { 140 });
    }
}
