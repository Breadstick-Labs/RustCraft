use super::*;

const FEET: Cell = [-1, Y, 0];
const WIN: u64 = 1_656_022;
fn yard() -> World {
    let mut w = World::new(726);
    w.set(-1, Y - 1, 0, Block::Stone);
    w.set(-1, Y, 0, Block::Air);
    w
}

#[test]
fn weather_deadlines_belong_to_one_issued_golem_and_survive_cold_reentry() {
    let mut life = carrier();
    let mut w = yard();
    let original = serde_json::to_value(&life).unwrap();
    assert!(original.get("copper_weather").is_none());
    life = serde_json::from_value(original).unwrap();
    life.weather_golems(&mut w);
    let Patina::Due(first) = life.copper_weather[&1] else {
        panic!()
    };
    assert!((504_000..=552_000).contains(&first));
    life.time = first - 1;
    let mut life = reload(&life);
    life.weather_golems(&mut w);
    assert_eq!(life.entities[0].form.coat(), 0);
    life.time = first + 552_000;
    let mut cold = World::new(726);
    life.weather_golems(&mut cold);
    assert_eq!(cold.loaded_count(), 0);
    assert_eq!(life.entities[0].form.coat(), 0);
    life.weather_golems(&mut w);
    assert_eq!(life.entities[0].form.coat(), 1);
    let Patina::Due(next) = life.copper_weather[&1] else {
        panic!()
    };
    assert!((504_000..=552_000).contains(&(next - first)));
    life = reload(&life);
    life.time += 1;
    life.weather_golems(&mut w);
    assert_eq!(life.entities[0].form.coat(), 2);
    assert!(admits_save(&life));
    let mut rejected = life.clone();
    rejected
        .copper_weather
        .insert(1, Patina::Due(life.time + 552_001));
    assert!(!admits_save(&reload(&rejected)));
    let mut rejected = life.clone();
    rejected.copper_weather.insert(2, Patina::Waxed);
    assert!(!admits_save(&reload(&rejected)));
    life.entities[0].body = Body::Creature(Creature::Cow);
    assert!(serde_json::from_value::<Life>(serde_json::to_value(&life).unwrap()).is_err());
    life.entities[0].form = Form::Natural;
    assert!(!admits_save(&reload(&life)));
}

#[test]
fn lightning_strips_one_stage_only_on_unwaxed_golems_without_taking_the_poppy() {
    for stage in 0..4 {
        for wax in [false, true] {
            let mut w = yard();
            let mut life = carrier();
            life.entities[0].form = Form::Copper {
                stage,
                carrying: true,
            };
            life.families.carried.insert(1, farming::POPPY);
            let old = if wax {
                Patina::Waxed
            } else {
                Patina::Due(514_000)
            };
            life.copper_weather.insert(1, old);
            let mut life = reload(&life);
            life.strike_creatures(&mut w, crate::environment::Lightning { at: FEET, tick: 0 });
            assert_eq!(life.entities[0].health, 7);
            assert_eq!(
                life.entities[0].form,
                Form::Copper {
                    stage: if wax { stage } else { stage.saturating_sub(1) },
                    carrying: true
                }
            );
            assert_eq!(
                life.copper_weather.get(&1).copied(),
                (wax || stage == 0).then_some(old)
            );
            assert!(admits_save(&reload(&life)));
        }
    }
}

#[test]
fn only_active_bare_oxidized_golems_with_air_at_their_feet_can_turn() {
    for stage in 0..4 {
        for wax in [false, true] {
            for block in [Block::Water, Block::GrassTuft, Block::Slab, Block::Air] {
                let mut w = yard();
                w.set(-1, Y, 0, block);
                w.set(-1, Y + 1, 0, Block::Stone);
                let mut life = carrier();
                life.time = WIN;
                life.entities[0].set_patina(stage);
                if wax {
                    life.copper_weather.insert(1, Patina::Waxed);
                }
                life = reload(&life);
                life.weather_golems(&mut w);
                if stage == 3 && !wax && block == Block::Air {
                    assert!(life.entities.is_empty());
                    assert_eq!(w.get(-1, Y, 0).copper_statue().unwrap().pose, 2);
                } else {
                    assert_eq!(w.get(-1, Y, 0), block);
                    assert_eq!(life.entities[0].form.coat(), stage);
                }
            }
        }
    }
}

#[test]
fn statue_releases_cargo_and_flower_once_and_reanimation_remembers_the_name() {
    let mut w = yard();
    let mut life = carrier();
    life.time = WIN - 1;
    life.entities[0].form = Form::Copper {
        stage: 3,
        carrying: true,
    };
    let parcel = Stack {
        count: 16,
        ..Stack::one(265)
    };
    life.copper_cargo.insert(1, parcel);
    life.families.carried.insert(1, farming::POPPY);
    life.names.insert(1, "Ember".into());
    life.weather_golems(&mut w);
    assert!(admits_save(&life));
    assert_eq!(life.entities.len(), 1);
    life.time += 1;
    life = reload(&life);
    life.weather_golems(&mut w);
    assert!(admits_save(&life));
    let mut life = reload(&life);
    life.weather_golems(&mut w);
    assert!(life.defeated.is_empty());
    assert_eq!(life.entities.len(), 2);
    assert!(life.copper_golem_cargo(1).is_none());
    assert!(!life.families.carried.contains_key(&1));
    for expected in [parcel, farming::POPPY] {
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s==expected))
        );
    }
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(258));
    let aim = Aim {
        feet: [-0.5, Y as f32, 3.5],
        direction: [0., -0.4, -0.9],
        slot: 0,
        hit: Some((FEET, [-1, Y, 1])),
        can_place: true,
    };
    for _ in 0..4 {
        assert_eq!(
            life.act(&mut w, &mut a, aim, false, Some(Command::Use))
                .changed,
            Some(FEET)
        );
        life = reload(&life);
    }
    assert_eq!(life.name_for(life.next_id), Some("Ember"));
    assert_eq!(life.entities.len(), 3);
    assert!(life.statue_names.is_empty());
    assert!(admits_save(&life));
}

#[test]
fn a_cold_footprint_does_not_warm_its_neighbor_or_settle_forged_gifts() {
    for fake in [None, Some(Stack::one(265))] {
        let mut life = carrier();
        let mut w = yard();
        life.entities[0].at[0] = -0.05;
        life.entities[0].form = Form::Copper {
            stage: 3,
            carrying: true,
        };
        if let Some(fake) = fake {
            life.families.carried.insert(1, fake);
        }
        life.time = WIN;
        assert_eq!(w.loaded_count(), 1);
        life.weather_golems(&mut w);
        assert_eq!(w.loaded_count(), 1);
        assert_eq!(life.entities.len(), 1);
        assert_eq!(w.loaded_block(FEET), Some(Block::Air));
        w.column(ChunkPos::at(0, 0));
        life.weather_golems(&mut w);
        assert!(w.loaded_block(FEET).unwrap().copper_statue().is_some());
        assert!(life.entities.is_empty());
        assert!(life.families.carried.is_empty());
    }
}

#[test]
fn all_four_poses_can_be_rolled_and_a_new_block_does_not_inherit_a_name() {
    let mut poses = BTreeSet::new();
    let mut w = yard();
    let mut life = carrier();
    life.entities[0].set_patina(3);
    life.names.insert(1, "Ember".into());
    for t in 1..=8192 {
        life.time = t;
        life.weather_golems(&mut w);
        if life.entities.is_empty() {
            let block = w.loaded_block(FEET).unwrap();
            let statue = block.copper_statue().unwrap();
            assert_eq!(statue.finish, 3);
            poses.insert(statue.pose);
            assert_eq!(life.statue_names[&FEET].to_string(), "Ember");
            assert!(life.change(&mut w, FEET, Block::Air));
            assert!(life.change(&mut w, FEET, block));
            assert!(life.statue_names.is_empty());
            if poses.len() == 4 {
                break;
            }
            life = carrier();
            life.entities[0].set_patina(3);
            life.names.insert(1, "Ember".into());
            w = yard();
        }
    }
    assert_eq!(poses, BTreeSet::from([0, 1, 2, 3]));
}
