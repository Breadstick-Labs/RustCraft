use super::*;
use crate::life::cages::Cage;
use Creature::*;

fn configured(kind: Creature, active: bool) -> Life {
    let mut life = Life::default();
    life.cages.insert(
        P,
        Cage::Trial {
            occupant: SpawnSpec::Adult(kind),
        },
    );
    life.relics.waves.insert(P, wave(1, active));
    life
}

fn wave(id: u64, active: bool) -> Wave {
    Wave {
        players: [33].into(),
        spawned: 1,
        living: active.then_some(id).into_iter().collect(),
        ..Wave::default()
    }
}

fn admits(life: &Life) -> bool {
    life.check_waves(|_| Ok(Block::EmptySpawner.trial_pose(false, 2)))
        .is_ok()
}

#[test]
fn every_hatchling_is_admissible_with_its_own_resolved_egg() {
    let world = World::new(64);
    let presets = Block::ALL
        .iter()
        .filter(|b| b.trial_spawner())
        .filter_map(|&b| eggs::configured(b));
    for egg in eggs::all().copied().chain(presets) {
        for roll in 0..64 {
            let mut life = Life::default();
            let mob = hatch::hatchling(&life, egg, [8.5, 116., 8.5], roll);
            let id = life.spawn_hatchling(&world, mob, roll);
            let actor = life.entities.iter().find(|e| e.id == id).unwrap();
            assert!(egg.can_be_member(actor), "{egg:?} roll {roll}");
            assert!(actor.valid_form(), "{egg:?} roll {roll}");
        }
    }
}

#[test]
fn an_omen_cannot_take_the_child_created_by_another_egg() {
    for kind in [Pig, Cow, Sheep, Goat, Villager, Horse, Chicken, Frog] {
        let mut life = configured(kind, true);
        life.entity([5.; 3], Body::Creature(kind), 10);
        life.entity([6.; 3], Body::Young(kind), 2);
        assert!(admits(&life), "{kind:?}");
        life.relics.waves.get_mut(&P).unwrap().living = [2].into();
        assert!(!admits(&life), "{kind:?}");

        // The baby could not be the single spent birth either. It can
        // still occupy a spare handle when its parent has disappeared.
        life.relics.waves.get_mut(&P).unwrap().living.clear();
        life.entities[1].health = 0;
        assert!(!admits(&life), "{kind:?}");
        life.entities.remove(0);
        assert!(admits(&life), "{kind:?}");
    }
}

#[test]
fn age_draws_growth_and_conversions_follow_the_original_egg() {
    for (kind, changed, random_age) in [
        (Pig, Pigman, false),
        (PiglinBrute, Pigman, false),
        (Piglin, Pigman, true),
        (Hoglin, Zoglin, true),
        (Zoglin, Zoglin, true),
        (Mooshroom, Cow, false),
    ] {
        for active in [true, false] {
            let mut life = configured(kind, active);
            life.entity([5.; 3], Body::Creature(kind), if active { 10 } else { 0 });
            for form in [kind, changed] {
                life.entities[0].body = Body::Creature(form);
                assert!(admits(&life), "{kind:?} -> {form:?}");
                life.entities[0].body = Body::Young(form);
                assert_eq!(admits(&life), random_age, "{kind:?} -> {form:?}");
            }
        }
    }
    for (occupant, kind) in [
        (SpawnSpec::Young(Frog), Frog),
        (SpawnSpec::ZombieVillager, Villager),
    ] {
        let mut life = configured(kind, true);
        life.cages.insert(P, Cage::Trial { occupant });
        life.entity([5.; 3], Body::Young(kind), 4);
        assert!(admits(&life));
        life.entities[0].body = Body::Creature(kind);
        assert!(admits(&life));
        if kind == Villager {
            life.entities[0].body = Body::Creature(Witch);
            assert!(admits(&life));
            life.entities[0].body = Body::Young(Witch);
            assert!(!admits(&life));
        }
    }
}

#[test]
fn a_trial_cannot_adopt_a_cube_from_before_sized_births() {
    for kind in [Slime, MagmaCube] {
        for (body, size) in [(Body::Creature(kind), 2), (Body::Young(kind), 1)] {
            for active in [true, false] {
                let mut life = configured(kind, active);
                life.entity([5.; 3], body, if active { 4 } else { 0 });
                // A legacy cube still moves and splits according to its
                // default size. Every trial writer recorded an actual draw.
                assert_eq!(life.entities[0].cube_size(), Some(size));
                assert!(life.entities[0].valid_form());
                assert!(!admits(&life));
                assert!(life.entities[0].set_cube_size(size));
                if !active {
                    life.entities[0].health = 0;
                }
                assert!(admits(&life));
            }
        }
    }
}

#[test]
fn a_resident_with_a_different_origin_cannot_pay_for_a_trial_birth() {
    let rooted = Form::Creaking {
        rooted: true,
        still: false,
        awake: false,
    };
    for (kind, form) in [
        (IronGolem, Form::Constructed),
        (Creaking, rooted),
        (Pillager, Form::Captain),
        (Vindicator, Form::Captain),
    ] {
        for active in [true, false] {
            let mut life = configured(kind, active);
            life.entity([5.; 3], Body::Creature(kind), if active { 4 } else { 0 });
            assert!(admits(&life), "{kind:?}");
            life.entities[0].form = form;
            assert!(life.entities[0].valid_form());
            assert!(!admits(&life), "{kind:?}");
            if !active {
                life.next_id += 1;
                assert!(admits(&life));
            }
        }
    }
}

#[test]
fn earlier_or_natural_residents_cannot_replace_active_or_spent_trial_births() {
    for active in [true, false] {
        for kind in [
            Sheep,
            Wolf,
            Creeper,
            Camel,
            Villager,
            GlowSquid,
            Vex,
            WanderingTrader,
            TraderLlama,
            Fox,
            Warden,
        ] {
            let mut life = configured(kind, active);
            life.entity([5.; 3], Body::Creature(kind), if active { 4 } else { 0 });
            assert!(admits(&life), "{kind:?}");
            match kind {
                Sheep => life.mill.get_or_insert_default().herd[1] = Some(1),
                Villager => life.mill.get_or_insert_default().trader = Some(1),
                Wolf => life.entities[0].carried_hp = Some(10),
                Creeper => {
                    life.wild_since.insert(1, 0);
                }
                Camel => {
                    life.sentries.residents.insert(1);
                }
                GlowSquid => life.glow_squids.get_mut(&1).unwrap().wild = true,
                WanderingTrader | TraderLlama => {
                    life.families.visitors.insert(1, 47_999);
                }
                Fox => {
                    life.families.trust.insert(1, [33, 47]);
                }
                Warden => {
                    life.recovery.emerging.insert(1, 136);
                }
                Vex => {
                    let mut brain = Brain::new(Mob::unowned(Vex, [5.; 3], false), 0);
                    brain.bind_vex(0, 600);
                    life.brains.insert(1, brain);
                }
                _ => unreachable!(),
            }
            assert!(!admits(&life), "{kind:?} active {active}");
            life.next_id = 2;
            life.relics.waves.insert(P, wave(2, active));
            assert!(admits(&life), "{kind:?} active {active}");
        }
    }
}

#[test]
fn neither_half_of_a_storm_trap_can_belong_to_a_trial() {
    let mut world = World::new(25);
    for x in 0..16 {
        for z in 0..16 {
            world.set(x, 108, z, Block::Stone);
        }
    }
    let at = [6.5, 109., 6.5];
    let mut life = configured(SkeletonHorse, true);
    life.storm_arrival(at);
    assert!(!admits(&life));

    life.storm_traps(&mut world, &[Observer::at(at)]);
    assert_eq!(life.horses.len(), 4);
    let mut riders = Vec::new();
    for (&id, horse) in &life.horses {
        life.relics.waves.insert(P, wave(id, true));
        assert!(!admits(&life));
        riders.push(horse.jockey.unwrap());
    }
    life.cages.insert(
        P,
        Cage::Trial {
            occupant: SpawnSpec::Adult(Skeleton),
        },
    );
    for id in riders {
        life.relics.waves.insert(P, wave(id, true));
        assert!(!admits(&life));
    }
    life.entity(at, Body::Creature(Skeleton), 20);
    life.relics.waves.insert(P, wave(life.next_id, true));
    assert!(admits(&life));
}

#[test]
fn only_the_formation_members_born_elsewhere_are_unavailable() {
    for (mount, rider, reserved) in [
        (Body::Creature(Spider), Skeleton, [false, true]),
        (Body::Creature(Spider), Stray, [false, true]),
        (Body::Creature(Chicken), Zombie, [false, true]),
        (Body::Creature(Strider), Pigman, [true, true]),
        (Body::Creature(ZombieHorse), Zombie, [true, true]),
        (Body::Creature(ZombieNautilus), Drowned, [true, true]),
        (Body::Creature(CamelHusk), Husk, [true, true]),
        (Body::Creature(CamelHusk), Parched, [true, true]),
        (Body::Creature(Ravager), Pillager, [true, true]),
        (Body::Young(Hoglin), Piglin, [false, false]),
        (Body::Young(Pigman), Pigman, [false, false]),
    ] {
        let mut life = Life::default();
        life.entity([5.; 3], mount, 4);
        life.entity([6.; 3], Body::Creature(rider), 4);
        life.jockeys.push(Jockey { mount: 1, rider: 2 });
        let other = life.other_births();
        assert_eq!(
            [other.contains(&1), other.contains(&2)],
            reserved,
            "{mount:?}"
        );
    }
}

#[test]
fn a_named_spider_rider_cannot_be_the_trial_skeleton() {
    for active in [true, false] {
        let mut life = configured(Skeleton, active);
        life.entity([5.; 3], Body::Creature(Spider), 4);
        life.entity(
            [6.; 3],
            Body::Creature(Skeleton),
            if active { 4 } else { 0 },
        );
        life.names.insert(2, "Maple".into());
        life.relics.waves.insert(P, wave(2, active));
        assert!(admits(&life));
        life.jockeys.push(Jockey { mount: 1, rider: 2 });
        assert!(!admits(&life));
        life.next_id = 3;
        life.relics.waves.insert(P, wave(3, active));
        assert!(admits(&life));
    }

    let mut spider = configured(Spider, true);
    spider.entity([5.; 3], Body::Creature(Spider), 4);
    spider.entity([6.; 3], Body::Creature(Skeleton), 4);
    spider.jockeys.push(Jockey { mount: 1, rider: 2 });
    assert!(admits(&spider));
}

#[test]
fn a_trial_ocelot_can_still_learn_to_trust_a_player() {
    let mut life = configured(Ocelot, true);
    life.entity([5.; 3], Body::Creature(Ocelot), 4);
    life.families.trust.insert(1, [33; 2]);
    assert!(admits(&life));
}

#[test]
fn a_despawn_clock_can_begin_after_hatching() {
    for kind in [Cod, Salmon, TropicalFish, Pufferfish, Chicken] {
        let mut life = configured(kind, true);
        life.entity([5.; 3], Body::Creature(kind), 2);
        life.wild_since.insert(1, 0);
        if kind == Chicken {
            life.recovery.jockey_chickens.insert(1);
        }
        assert!(admits(&life), "{kind:?}");
    }
}

#[test]
fn a_fish_released_from_a_bucket_has_its_own_handle() {
    for active in [true, false] {
        for released in [true, false] {
            let mut life = configured(Cod, active);
            life.fish_arrival(
                [5.; 3],
                crate::fish::Fish::Cod,
                if active { 3 } else { 0 },
                released,
            );
            assert_eq!(admits(&life), !released);
        }
    }
}

#[test]
fn a_custom_slime_and_a_chamber_slime_need_distinct_compatible_births() {
    let other = [5, 100, 2];
    let possible = |custom, chamber| matches!(custom, 1 | 2 | 4) && matches!(chamber, 2 | 3);
    for active in [true, false] {
        let mut life = configured(Slime, active);
        life.relics.waves.insert(other, wave(2, active));
        for _ in 0..2 {
            life.entity([5.; 3], Body::Creature(Slime), 4);
        }
        for a in 1..=4 {
            for b in 1..=4 {
                for (actor, units) in life.entities.iter_mut().zip([a, b]) {
                    assert!(actor.set_cube_size(units));
                    if !active {
                        actor.health = 0;
                    }
                }
                let result = life.check_waves(|p| {
                    let kind = if p == P {
                        Block::EmptySpawner
                    } else {
                        Block::TrialSlimeSpawner
                    };
                    Ok(kind.trial_pose(false, 2))
                });
                assert_eq!(
                    result.is_ok(),
                    possible(a, b) || !active && possible(b, a),
                    "active {active}, custom {a}, chamber {b}"
                );
            }
        }
    }
}

#[test]
fn marked_cube_sizes_must_match_the_body_that_moves_and_splits() {
    for kind in [Slime, MagmaCube] {
        let mut life = configured(kind, true);
        life.entity([5.; 3], Body::Creature(kind), 4);
        for units in 1..=4 {
            if !life.entities[0].set_cube_size(units) {
                assert_eq!((kind, units), (MagmaCube, 3));
                continue;
            }
            assert!(life.entities[0].valid_form());
            life.entities[0].body = if units == 1 {
                Body::Creature(kind)
            } else {
                Body::Young(kind)
            };
            assert!(!life.entities[0].valid_form());
        }
    }
}
