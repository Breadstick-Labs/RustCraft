use super::*;
use rustcraft_survival::fish::COLORS;

#[test]
fn companions_share_pose_and_collar_between_the_bench_and_the_herd() -> Result<()> {
    let mut keys = HashSet::new();
    for kind in [Creature::Cat, Creature::Wolf] {
        for young in [false, true] {
            for &variant in kind.coats_at(young) {
                for pose in ["watch", "sit"] {
                    let mut palettes = [HashSet::new(), HashSet::new()];
                    for (n, color) in COLORS.iter().enumerate() {
                        let d = preview(
                            &format!("mob:{}", kind.symbol()),
                            &format!(
                                "variant {variant} bonded {pose} {} collar {} frame 20",
                                if young { "young" } else { "" },
                                color.replace(' ', "")
                            ),
                        )?;
                        let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
                        d.companion(&mut e);
                        d.exercise.unwrap().pose(20, &mut e);
                        assert!(e.bonded());
                        assert_eq!(e.collar_dye(), Some(15 - n as u8));
                        assert_eq!(e.seated(), pose == "sit");
                        assert_eq!(d.approach(9, young), 0.);
                        let key = CreatureModel::of(&e).unwrap();
                        assert!(
                            keys.insert(key),
                            "{kind:?} {variant} {pose} {color} {young}"
                        );
                        for (i, style) in [false, true].into_iter().enumerate() {
                            let mut mesh = vec![];
                            key.append_with_style(&mut mesh, [0.; 3], style);
                            assert!(mesh.iter().any(|v| v.pos[1] == 0.));
                            assert!(
                                mesh.iter()
                                    .all(|v| v.pos[1] >= 0. && v.pos.iter().all(|x| x.is_finite()))
                            );
                            let mut hash = std::collections::hash_map::DefaultHasher::new();
                            use std::hash::Hasher;
                            hash.write(bytemuck::cast_slice(&mesh));
                            assert!(palettes[i].insert(hash.finish()), "{kind:?} {color}");
                        }
                    }
                }
            }
        }
    }
    let d = preview("mob:Parrot", "sit frame 20")?;
    let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
    let before = CreatureModel::of(&e);
    d.companion(&mut e);
    assert!(e.seated() && e.collar_dye().is_none());
    assert!(before != CreatureModel::of(&e));
    let mut v = vec![];
    CreatureModel::of(&e).unwrap().append(&mut v, [0.; 3]);
    assert!(v.iter().all(|v| !matches!(v.tile & 255, 102 | 103)));
    for (key, options) in [
        ("mob:Parrot", "sit collar White"),
        ("mob:Ocelot", "bonded sit"),
        ("mob:Fox", "bonded collar Blue"),
        ("mob:Wolf", "collar Red"),
        ("mob:Wolf", "sit walk"),
        ("mob:Cat", "sit collar Blue collar Lime"),
        ("mob:Cat", "sit collar Teal"),
        ("mob:Donkey", "bonded sit"),
        ("mob:Pig", "sit"),
    ] {
        assert!(preview(key, options).is_err(), "{key} {options}");
    }
    Ok(())
}

#[test]
fn couriers_and_cave_bats_replay_their_own_exercises_both_ways() -> Result<()> {
    for (name, key) in [("Allay", "deliver"), ("Allay", "dance"), ("Bat", "roost")] {
        let d = preview(&format!("mob:{name}"), key)?;
        let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
        for f in (0..80).chain((0..80).rev()) {
            d.exercise.unwrap().pose(f, &mut e);
            let expected = match key {
                "deliver" => u8::from((10..68).contains(&f)),
                "dance" => {
                    if (10..65).contains(&f) {
                        5
                    } else {
                        1
                    }
                }
                _ => u8::from((14..60).contains(&f)),
            };
            assert_eq!(e.fleece, expected);
            assert_eq!(d.approach(f, false), 0.);
        }
        let other = if name == "Allay" {
            "mob:Bat"
        } else {
            "mob:Allay"
        };
        assert!(preview(other, key).is_err());
    }
    Ok(())
}
