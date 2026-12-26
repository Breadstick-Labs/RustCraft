#[test]
fn worn_trim_follows_the_tossed_plate_and_returns_once() {
    use rustcraft_survival::life::villagers::{Origin, Outfit, Profession};
    use rustcraft_survival::workshop::Kind;
    for (patient, accepts) in [(false, true), (false, false), (true, true), (true, false)] {
        for metal in [None, Some(605), Some(266)] {
            let mut g = if patient {
                let mut g = Game::new(if accepts { 25 } else { 73 });
                g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
                g.life.time = 3_600_000;
                g.life.set_world_time(17_999);
                cure_job_patient(
                    &mut g,
                    [8.5, 116., 5.5],
                    Body::Creature(Creature::Zombie),
                    Outfit {
                        origin: Origin::Desert,
                        profession: Profession::Cleric,
                    },
                );
                g
            } else {
                winter_zombie(if accepts { 2 } else { 1 })
            };
            let id = g.life.entities[0].id;
            let plate = Stack {
                meta: 21,
                ..Stack::one(311)
            };
            let gear = metal.map_or(plate, |addition| {
                let mut smith = Explorer::default();
                smith.station = Station::Workshop([0; 3], Kind::Smithing);
                smith.pack.grid.slots[..3].copy_from_slice(&[
                    stack(729, 1),
                    Some(plate),
                    stack(addition, 1),
                ]);
                smith.workshop().unwrap().result
            });
            let drops = |g: &Game| {
                g.life
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==gear))
                    .count()
            };
            snow_pen(&mut g);
            g.actor.pack.items.belt[0] = Some(gear);
            g.player.feet[2] = 7.7;
            g.press(0, Command::Toss);
            assert_eq!(g.actor.pack.items.belt[0], None);
            assert_eq!(drops(&g), 1);
            g.player.feet[2] = 8.2;
            g.wait(49);
            winter_checkpoint(&mut g);
            let visible = g.life.visible(g.player.feet);
            let view = g.life.village_view(g.player.feet, g.actor.owner, &visible);
            assert!(view.valid() && view.equipment_matches(&visible));
            assert_eq!(
                drops(&g),
                usize::from(!accepts),
                "patient={patient}, accepts={accepts}"
            );
            if patient {
                assert_eq!(
                    view.patient(id).unwrap().gear[2],
                    if accepts { 311 } else { 0 }
                );
            } else {
                assert_eq!(saved_equipment(&g, id, 2), accepts.then_some(gear));
            }
            let mut expected = [0; 4];
            if accepts && metal.is_some() {
                expected[1] = gear.worn_appearance();
            }
            assert_eq!(view.trims_for(id), expected);
            assert_eq!(view.equipment_for(id).1 & 4, 0);

            // A nondamaging removal keeps wear and decoration comparable.
            g.life
                .entities
                .iter_mut()
                .find(|e| e.id == id)
                .unwrap()
                .health = 0;
            for _ in 0..2 {
                g.wait(1);
                winter_checkpoint(&mut g);
                assert_eq!(drops(&g), 1);
                assert!(
                    g.life
                        .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet))
                        .armor_trims
                        .is_empty()
                );
            }
        }
    }
}
