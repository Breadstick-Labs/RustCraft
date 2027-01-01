use super::*;

#[test]
fn survivors_swim_then_flop_then_suffocate_across_a_save() {
    let (mut life, mut world) = tank(true);
    for (i, fish) in [
        Fish::Cod,
        Fish::Salmon(Size::Large),
        Fish::Pufferfish(Puff::Calm),
        reef(),
    ]
    .into_iter()
    .enumerate()
    {
        life.fish_arrival([i as f32 - 1.5, 116., 0.5], fish, 3, true);
    }
    let start = life.entities.clone();
    for _ in 0..50 {
        life.tick(&mut world, &[[12.5, 116., 0.5]]);
    }
    assert_eq!(life.entities.len(), 4);
    for (e, original) in life.entities.iter().zip(start) {
        assert_ne!(e.at, original.at, "{:?}", e.body);
        assert_eq!(life.swimmers[&e.id].dry, 0);
        assert_eq!(e.health, 3);
    }
    let (mut life, mut world) = tank(false);
    life.fish_arrival(AT, Fish::Cod, 3, true);
    let id = life.entities[0].id;
    for t in 1..=340 {
        life.tick(&mut world, &[FEET]);
        if t == 1 {
            assert!(life.entities[0].at[1] > 116.);
        }
        if t == 319 {
            life = reload(&life);
            assert_eq!(life.swimmers[&id].dry, 319);
            assert_eq!(life.entities[0].health, 3);
        }
        if (320..340).contains(&t) {
            assert_eq!(life.entities[0].health, 1);
        }
    }
    assert!(life.swimmers.is_empty() && life.valid_fish());
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s.id==349))
    );
}

#[test]
fn rewetting_restores_air_and_a_released_fish_ignores_distance_despawn() {
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Cod, 3, true);
    life.fish_arrival(FEET, reef(), 3, false);
    let id = life.entities[0].id;
    life.swimmers.get_mut(&id).unwrap().dry = 319;
    life.tick(&mut world, &[FEET]);
    assert_eq!(life.entities[0].health, 3);
    assert_eq!(life.swimmers[&id].dry, 0);
    let mut life = reload(&life);
    life.tick(&mut world, &[[160.5, 116., 0.5]]);
    assert_eq!(life.entities.len(), 1);
    assert_eq!(life.entities[0].id, id);
    assert!(life.valid_fish());
}

#[test]
fn pufferfish_expand_near_vulnerable_players_and_relax_in_two_stages() {
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Pufferfish(Puff::Calm), 3, true);
    let mut visitor = Observer::at(AT);
    visitor.vulnerable = false;
    for t in 1..=5 {
        life.time = t;
        life.wildlife_step(&mut world, std::slice::from_ref(&visitor));
        assert_eq!(life.entities[0].form.puff() as u8, 0);
    }
    for t in 1..=42 {
        let feet = life.entities[0].at;
        life.time += 1;
        life.wildlife_step(&mut world, &[Observer::at(feet)]);
        assert_eq!(
            life.entities[0].form.puff() as u8,
            match t {
                1 => 0,
                2..=41 => 1,
                _ => 2,
            }
        );
        if t == 1 || t == 40 {
            life = reload(&life);
        }
    }
    life = reload(&life);
    let id = life.entities[0].id;
    for n in [-103, 42] {
        let mut data = to_value(&life).unwrap();
        data["swimmers"][id.to_string()]["alarm"] = n.into();
        assert!(from_value::<Life>(data).is_err());
    }
    for t in 1..=103 {
        life.time += 1;
        life.wildlife_step(&mut world, &[Observer::at([12.5, 116., 0.5])]);
        assert_eq!(
            life.entities[0].form.puff() as u8,
            match t {
                1..=62 => 2,
                63..=102 => 1,
                _ => 0,
            }
        );
    }
}

#[test]
fn pufferfish_ignore_the_quiet_species_and_restart_a_warning_after_retreat() {
    use Creature::*;
    let (base, mut w) = tank(true);
    for (kind, young, scary) in [
        (Dolphin, false, false),
        (Turtle, false, false),
        (Frog, true, false),
        (Guardian, false, false),
        (ElderGuardian, false, false),
        (SulfurCube, false, false),
        (Squid, false, false),
        (GlowSquid, false, false),
        (Nautilus, false, false),
        (ZombieNautilus, false, false),
        (TropicalFish, false, false),
        (Pufferfish, false, false),
        (Cod, false, false),
        (Salmon, false, false),
        (Axolotl, false, true),
        (Axolotl, true, true),
        (Drowned, false, true),
        (Frog, false, true),
    ] {
        let mut life = base.clone();
        life.fish_arrival(AT, Fish::Pufferfish(Puff::Calm), 3, true);
        life.entity(
            [2., 116., 0.5],
            if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            },
            kind.max_hp(),
        );
        for t in 1..=3 {
            life.time = t;
            life.entities[0].at = AT;
            life.entities[1].at = [2., 116., 0.5];
            life.wildlife_step(&mut w, &[Observer::at([12., 116., 0.5])]);
        }
        assert_eq!(
            life.entities[0].form.puff() as u8,
            u8::from(scary),
            "{kind:?}, young={young}"
        );
    }

    let mut life = base;
    life.fish_arrival(AT, Fish::Pufferfish(Puff::Calm), 3, true);
    let edge = 0.5 + life.entities[0].collision_body().unwrap().radius() + 0.3 + 2.;
    for t in 1..=160 {
        life.time = t;
        life.entities[0].at = AT;
        let x = match t {
            1..=3 => edge + 0.001,
            4..=43 | 80.. => edge - 0.001,
            _ => 12.,
        };
        life.wildlife_step(&mut w, &[Observer::at([x, 116., 0.5])]);
        if t == 78 {
            life = reload(&life);
        }
        assert_eq!(
            life.entities[0].form.puff() as u8,
            match t {
                1..=4 => 0,
                5..=120 => 1,
                _ => 2,
            },
            "tick {t}"
        );
    }
}

#[test]
fn swollen_spines_respect_quiet_species_and_poison_immunity_on_contact() {
    use Creature::*;
    let (base, mut w) = tank(true);
    for (kind, hit, poison) in [
        (Dolphin, false, false),
        (Turtle, false, false),
        (Drowned, true, false),
        (Spider, true, false),
        (Zombie, true, false),
        (Axolotl, true, true),
        (Cow, true, true),
    ] {
        let mut l = base.clone();
        l.fish_arrival(AT, Fish::Pufferfish(Puff::Full), 3, true);
        l.entity([0.8, 116., 0.5], Body::Creature(kind), kind.max_hp());
        let id = l.entities[1].id;
        l.time = 1;
        l.recent_hits.credit(id, l.time, 19, true, false);
        l.wildlife_step(&mut w, &[Observer::at([12., 116., 0.5])]);
        let credit = l.recent_hits.claim(id, l.time).unwrap();
        assert_eq!(credit.owner(), Some(19));
        assert_eq!(credit.direct(), (!hit).then_some(19), "{kind:?}");
        assert_eq!(
            l.entities[1].health,
            kind.max_hp()
                - match kind {
                    Drowned | Zombie => 2,
                    _ if hit => 3,
                    _ => 0,
                },
            "{kind:?}"
        );
        assert_eq!(
            l.alchemy.active(id, Effect::Poison).map(|d| d.ticks),
            poison.then_some(120),
            "{kind:?}"
        );
    }
}

#[test]
fn spines_poison_on_a_fractional_hit_without_reapplying_during_recovery() {
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Pufferfish(Puff::Warning), 3, true);
    let mut actor = Explorer::default();
    let mut helm = Stack::one(310);
    let mut spells = helm.spells();
    spells.add(0, 4);
    helm.enchant(spells);
    actor.gear.armor[0] = Some(helm);
    actor.gear.armor[1] = Some(Stack::one(311));
    let e = &life.entities[0];
    let mut protected = Explorer::default();
    protected.gear.rescue_hearts();
    touch(&mut world, e, &mut protected, AT, Difficulty::Normal);
    assert_eq!(protected.vitals.exact_health(), 20.);
    assert_eq!(protected.gear.absorption(), 6);
    assert_eq!(protected.gear.active(Effect::Poison), Some(0));
    touch(&mut world, e, &mut actor, AT, Difficulty::Normal);
    assert_eq!(actor.vitals.health, 20);
    assert!((actor.vitals.exact_health() - 19.0144).abs() < 1e-5);
    assert_eq!(actor.gear.active(Effect::Poison), Some(0));
    actor.gear.effects.clear();
    touch(&mut world, e, &mut actor, AT, Difficulty::Normal);
    assert_eq!(actor.gear.active(Effect::Poison), None);
}

#[test]
fn spines_respect_difficulty_visibility_and_hit_recovery() {
    use Difficulty::*;
    let (mut life, mut world) = tank(true);
    life.fish_arrival(AT, Fish::Pufferfish(Puff::Warning), 3, true);
    for (difficulty, damage) in [
        (Peaceful, [0, 0]),
        (Easy, [2, 3]),
        (Normal, [2, 3]),
        (Hard, [3, 5]),
    ] {
        for level in [1u8, 2] {
            let e = &mut life.entities[0];
            e.form = Form::Puffer(Puff::ALL[level as usize]);
            let mut a = Explorer::default();
            touch(&mut world, e, &mut a, FEET, difficulty);
            assert_eq!(a.vitals.health, 20);
            a.mode = Mode::Creative;
            touch(&mut world, e, &mut a, AT, difficulty);
            assert_eq!(a.vitals.health, 20);
            a.mode = Mode::Survival;
            for _ in 0..2 {
                touch(&mut world, e, &mut a, AT, difficulty);
            }
            let expected = damage[level as usize - 1];
            assert_eq!(a.vitals.health, 20 - expected);
            if expected == 0 {
                assert!(a.gear.effects.is_empty());
            } else {
                assert_eq!(a.gear.effects.len(), 1);
                let dose = a.gear.effects[0];
                assert_eq!(
                    (dose.effect, dose.ticks),
                    (Effect::Poison, u16::from(level) * 60)
                );
            }
        }
    }
}

#[test]
fn natural_ocean_schools_obey_depth_local_cap_and_animal_rule() {
    use rustcraft_voxel::Generator;
    for g in [Generator::Trials, Generator::Watersheds] {
        let mut world = World::with_generator(78, g);
        let mut seen = BTreeSet::new();
        let mut sampled = 0;
        // Include all nine water regions even when the coast is several
        // thousand blocks from the starting pasture.
        let coast = [
            (-4040, -5000),
            (-3976, -5000),
            (-3528, -5000),
            (-3464, -5000),
            (-3400, -5000),
            (-3336, -5000),
            (-1416, -5000),
            (3192, -5000),
            (3000, -4872),
        ];
        let route = (0..96).map(|panel| ((panel % 12 - 6) * 96 + 48, (panel / 12 - 4) * 96 + 48));
        for (x, z) in coast.into_iter().chain(route) {
            if !world.habitat(x, 57, z).is_ocean() {
                continue;
            }
            let feet = [x as f32 + 0.5, 64., z as f32 + 0.5];
            let mut life = Life::default();
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            let q = rustcraft_voxel::ChunkPos::at(x, z);
            for dx in -3..=3 {
                for dz in -3..=3 {
                    world.column(rustcraft_voxel::ChunkPos {
                        x: q.x + dx,
                        z: q.z + dz,
                    });
                }
            }
            life.spawn_near(&mut world, &[feet]);
            assert!(life.entities.is_empty());
            life.rules.spawn_animals = true;
            for roll in 0..12u64 {
                life.time = 20 * roll;
                life.spawn_near(&mut world, &[feet]);
            }
            sampled += 1;
            assert!(life.valid_fish());
            assert!(life.swimmers.len() < 20 + 8);
            for e in &life.entities {
                let Some(fish) = life.fish_at(e) else {
                    continue;
                };
                assert!(dist(feet, e.at) > 24. * 24.);
                seen.insert(fish.kind() as u8);
                assert!((50.0..=63.0).contains(&e.at[1]));
                assert!(at(&mut world, cell(e.at)).is_water());
            }
            if seen.len() == 4 {
                break;
            }
        }
        assert_eq!(
            seen.len(),
            4,
            "{g:?} ocean samples={sampled}, kinds={seen:?}"
        );
    }
}

#[test]
fn defeated_pufferfish_sting_explorers_only_while_the_spines_are_visible() {
    for puff in Puff::ALL {
        let (mut life, mut world) = tank(true);
        life.rules.difficulty = Difficulty::Normal;
        life.fish_arrival(AT, Fish::Pufferfish(puff), 3, true);
        let mut e = life.entities.remove(0);
        e.health = 0;
        life.finish_creature(&mut world, e, 3);
        let mut actor = Explorer::default();
        life.tick_actor(&mut world, &mut actor, AT, false);
        assert_eq!(actor.vitals.health, [20, 18, 17][puff as usize]);
        assert_eq!(actor.gear.effects.is_empty(), puff == Puff::Calm);
        for _ in 0..5 {
            life.tick(&mut world, &[AT]);
        }
        let mut later = Explorer::default();
        life.tick_actor(&mut world, &mut later, AT, false);
        assert_eq!(later.vitals.health, 20);
        assert!(later.gear.effects.is_empty());
    }
}

#[test]
fn a_fish_must_touch_the_actual_water_surface_to_restore_air() {
    let (base, mut w) = tank(false);
    let slab = Block::from_item(44, 0).unwrap().with_waterlogged(true);
    for (fluid, lift, wet) in [
        (Block::Water, 0., true),
        (Block::Water, 0.95, false),
        (Block::WaterFlow7, 0., true),
        (Block::WaterFlow7, 0.25, false),
        (Block::BubbleColumn, 0., true),
        (slab, 0.5, true),
        (slab, 0.95, false),
        (Block::Air, 0., false),
    ] {
        w.set(0, 116, 0, fluid);
        for fish in [
            Fish::Cod,
            Fish::Salmon(Size::Small),
            reef(),
            Fish::Pufferfish(Puff::Calm),
        ] {
            let mut l = base.clone();
            l.fish_arrival(above(AT, lift), fish, 3, true);
            let id = l.entities[0].id;
            l.swimmers.get_mut(&id).unwrap().dry = 319;
            l.tick(&mut w, &[FEET, FEET]);
            assert_eq!(
                l.entities[0].health,
                if wet { 3 } else { 1 },
                "{fluid:?} {lift} {fish:?}"
            );
            assert_eq!(l.swimmers[&id].dry, if wet { 0 } else { 300 });
        }
    }
}

#[test]
fn a_distant_pair_does_not_change_the_local_school_limit() {
    for (fish, limit) in [(Fish::Cod, 8), (Fish::Salmon(Size::Large), 5), (reef(), 8)] {
        let (base, mut w) = tank(true);
        for x in 9..=13 {
            for z in -2..=2 {
                for y in 116..=117 {
                    w.set(x, y, z, Block::Water);
                }
            }
        }
        for n in [1, 5, 6, 7, 8, 9, 10] {
            let mut life = base.clone();
            for _ in 0..2 {
                life.fish_arrival([11.5, 116.5, 0.5], fish, 3, true);
            }
            for _ in 0..n {
                life.fish_arrival(above(AT, 0.5), fish, 3, true);
            }
            life.tick(&mut w, &[FEET]);
            for (rank, e) in life.entities[2..].iter().enumerate() {
                assert_eq!(
                    life.brains[&e.id].plan.until == life.time + 8,
                    rank % limit != 0,
                    "{fish:?} n={n} rank={rank}"
                );
            }
        }
    }
}

#[test]
fn crowded_schools_form_a_second_group_and_promote_after_capture() {
    for (fish, limit) in [(Fish::Cod, 8), (Fish::Salmon(Size::Large), 5), (reef(), 8)] {
        let (mut life, mut world) = tank(true);
        for i in 0..limit + 2 {
            let mut p = AT;
            p[0] = if i < limit { -1.5 } else { 1.5 };
            p[1] += 0.5;
            life.fish_arrival(p, fish, 3, true);
        }
        let follower = life.entities.last().unwrap().id;
        let oldest = life.entities[0].id;
        life.tick(&mut world, &[FEET]);
        let plan = life.brains[&follower].plan;
        assert_eq!(plan.until, life.time + 8);
        assert!(plan.destination[0] > 1.5);
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(326));
        assert!(life.capture_fish(&world, &mut actor, 0, 0));
        assert_eq!(
            Fish::release(actor.pack.items.belt[0].unwrap(), 0),
            Some((fish, 3))
        );
        assert!(!life.swimmers.contains_key(&oldest));
        life = reload(&life);
        life.brains.clear();
        life.tick(&mut world, &[FEET]);
        // The former follower now leads the overflow group.
        assert_ne!(life.brains[&follower].plan.until, life.time + 8);
        assert!(life.valid_fish());
    }
}

#[test]
fn salmon_size_survives_growth_and_controls_clearance_selection_and_both_views() {
    for (roll, size, width, height) in [
        (0, Size::Small, 0.35, 0.2),
        (6, Size::Medium, 0.7, 0.4),
        (16, Size::Large, 1.05, 0.6),
    ] {
        let (mut life, mut w) = tank(true);
        let fish = Fish::Salmon(size);
        let bucket = Stack::one(crate::fish::SALMON_BUCKET);
        assert_eq!(Fish::release(bucket, roll), Some((fish, 3)));
        let saved = fish.bucket(2).unwrap();
        for other in 0..19 {
            assert_eq!(Fish::release(saved, other), Some((fish, 2)));
        }
        life.fish_arrival(AT, fish, 2, true);
        life.entities[0].age = 23999;
        life = reload(&life);
        life.tick(&mut w, &[]);
        let e = &life.entities[0];
        assert_eq!(e.age, 24000);
        assert_eq!(life.fish_at(e), Some(fish));
        let me = e.collision_body().unwrap();
        let r = width * 0.5;
        assert!((me.radius() - r).abs() < 1e-6);
        assert!((me.height() - height).abs() < 1e-6);
        for eye in [FEET, [0.5, 116., -2.5]] {
            let visible = life.visible(eye);
            let view = life.fish_view(eye, &visible);
            assert!(view.valid(&visible));
            assert_eq!(view.animal(&visible[0]), Some(fish));
            let shown = visible[0].collision_body().unwrap();
            assert_eq!((shown.radius(), shown.height()), (me.radius(), me.height()));
        }

        // The interaction ray includes the standard 0.1 selection margin.
        let selects = |dx, dy| {
            life.creature_target([0.5 + dx, 116. + dy, 2.5], [0., 0., -1.], 4.)
                .is_some()
        };
        w.set(1, 116, 0, Block::Stone);
        for (gap, free) in [(-0.002, false), (0.002, true)] {
            assert_eq!(terrain::fits(&mut w, me, [1. - r - gap, 116., 0.5]), free);
            assert_eq!(selects(r + 0.1 + gap, 0.1), !free);
            assert_eq!(selects(0., height + 0.1 + gap), !free);
        }
        w.set(1, 116, 0, Block::Water);
        w.set(0, 117, 0, Block::Stone);
        for (gap, free) in [(-0.002, false), (0.002, true)] {
            assert_eq!(
                terrain::fits(&mut w, me, [0.5, 117. - height - gap, 0.5]),
                free
            );
        }
    }
}
