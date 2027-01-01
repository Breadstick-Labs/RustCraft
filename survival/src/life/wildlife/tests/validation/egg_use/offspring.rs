use super::*;

fn parent(kind: Creature) -> Life {
    let mut life = Life::default();
    life.entity(point(0, 0), Body::Creature(kind), kind.max_hp());
    life
}

fn egg(kind: Creature) -> Stack {
    Stack {
        meta: u64::from(kind.egg().unwrap().meta),
        ..Stack::one(383)
    }
}

fn offspring(w: &mut World, mut life: Life, kind: Creature, off: bool) -> Life {
    let mut actor = Explorer {
        owner: 17,
        ..Default::default()
    };
    let aim = Aim {
        feet: point(0, 2),
        direction: [0., -0.58, -1.],
        slot: 3,
        hit: None,
        can_place: true,
    };
    let stack = Some(Stack {
        count: 2,
        ..egg(kind)
    });
    if off {
        actor.gear.offhand = stack;
    } else {
        actor.pack.items.belt[aim.slot] = stack;
    }
    life.act(w, &mut actor, aim, false, Some(Command::Use));
    assert_eq!(actor.gear.offhand, off.then(|| egg(kind)), "{kind:?}");
    assert_eq!(
        actor.pack.items.belt[aim.slot],
        (!off).then(|| egg(kind)),
        "{kind:?}"
    );
    let life = reload(&life);
    crate::migration::validate_world(
        Dimension::Overworld,
        &life,
        &Default::default(),
        [&actor].into_iter(),
    )
    .unwrap_or_else(|error| panic!("{kind:?} invalid after reload: {error}"));
    assert_eq!(life.entities.len(), 2, "{kind:?}");
    let child = &life.entities[1];
    assert!(matches!(child.body, Body::Young(k) if k == kind));
    assert_eq!(child.weapon(), Weapon::Bare);
    assert_eq!(life.pick_egg(1), Some(egg(kind)));
    life
}

#[test]
fn undead_roll_for_scavenging_without_natural_loadouts_or_extra_riders() {
    let (_, mut w) = arena();
    for kind in [Zombie, Husk, Frostbite, Pigman, Drowned] {
        if kind == Drowned {
            for x in -1..=1 {
                for z in -1..=1 {
                    for y in Y..=Y + 1 {
                        w.set(x, y, z, Block::Water);
                    }
                }
            }
        }
        let mut draws = [false; 2];
        for time in 3_600_000..3_600_016 {
            let mut life = parent(kind);
            life.rules.difficulty = Difficulty::Hard;
            life.time = time;
            let life = offspring(&mut w, life, kind, true);
            let baby = &life.entities[1];
            assert_eq!(baby.health, kind.max_hp());
            let saved = serde_json::to_value(&life.recovery).unwrap();
            let enabled = saved["scavengers"].get(baby.id.to_string()).is_some();
            draws[usize::from(enabled)] = true;
            if draws == [true; 2] {
                break;
            }
        }
        assert_eq!(draws, [true; 2], "{kind:?}");
    }
    let life = offspring(&mut w, parent(Squid), Squid, true);
    assert_eq!(life.entities[1].health, Squid.max_hp());
}

#[test]
fn a_strider_or_frostbite_egg_respects_the_parents_walkable_surface() {
    for (kind, floor) in [(Strider, Block::Lava), (Frostbite, Block::PowderSnow)] {
        let (_, mut w) = arena();
        for x in -1..=1 {
            for z in -1..=1 {
                w.set(x, Y - 1, z, Block::Air);
            }
        }
        w.set(0, Y - 1, 0, floor);
        let mut life = parent(kind);
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(egg(kind));
        assert!(life.egg_on_mob(&mut w, &mut actor, 0, 0));
        assert_eq!(actor.pack.items.belt[0], Some(egg(kind)));
        assert_eq!(life.entities.len(), 1);

        w.set(1, Y - 1, 0, floor);
        let life = offspring(&mut w, life, kind, false);
        assert_eq!(life.entities[1].at, point(1, 0), "{kind:?}");
    }
}

#[test]
fn flying_egg_offspring_can_emerge_above_or_below_a_crowded_pen() {
    for (kind, side, rise, drop) in [(HappyGhast, 3, 4., -1.), (Bee, 1, 0.6, -0.45)] {
        let (_, mut w) = arena();
        for (x, z) in [(side, 0), (-side, 0), (0, side), (0, -side)] {
            w.set(x, Y, z, Block::Stone);
        }
        let mut actor = Explorer::default();
        for below in [false, true] {
            let mut life = parent(kind);
            let upper = above(point(0, 0), rise);
            if below {
                life.growth_players.push(upper);
                w.set(0, Y - 1, 0, Block::Air);
            }
            actor.pack.items.belt[0] = Some(egg(kind));
            assert!(life.egg_on_mob(&mut w, &mut actor, 0, 0));
            assert_eq!(actor.pack.items.belt[0], None, "{kind:?}");
            let life = reload(&life);
            assert_eq!(life.entities.len(), 2);
            let child = &life.entities[1];
            assert!(matches!(child.body, Body::Young(k) if k == kind));
            assert_eq!(
                child.at,
                above(point(0, 0), if below { drop } else { rise })
            );
        }
    }
}

#[test]
fn a_ghastling_egg_cannot_cross_a_slab_to_reach_clear_space() {
    let (_, mut w) = arena();
    for (x, z) in [(3, 0), (-3, 0), (0, 3), (0, -3)] {
        w.set(x, Y, z, Block::Stone);
    }
    let mut life = parent(HappyGhast);
    life.entities[0].body = Body::Young(HappyGhast);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(egg(HappyGhast));
    w.set(0, Y + 2, 0, Block::Slab);
    assert!(life.egg_on_mob(&mut w, &mut actor, 0, 0));
    assert_eq!(actor.pack.items.belt[0], Some(egg(HappyGhast)));
    assert_eq!(life.entities.len(), 1);
    w.set(0, Y + 2, 0, Block::Air);
    assert!(life.egg_on_mob(&mut w, &mut actor, 0, 0));
    assert_eq!(actor.pack.items.belt[0], None);
    assert_eq!(life.entities[1].at, above(point(0, 0), 4.));
}

#[test]
fn sulfur_offspring_is_small_without_copying_the_parents_block() {
    let (_, mut w) = arena();
    let mut life = parent(SulfurCube);
    assert!(life.give_block(0, Stack::one(1)));
    let life = offspring(&mut w, life, SulfurCube, true);
    assert_eq!(life.entities[1].health, 4);
    assert_eq!(life.carried(&life.entities[0]), Some(Stack::one(1)));
    assert_eq!(life.carried(&life.entities[1]), None);
}

#[test]
fn fox_kit_remembers_the_local_player_after_a_first_tame_in_another_dimension() {
    let (_, mut w) = arena();
    let mut parked = parent(Fox);
    let adult = parked.entities[0].id;
    parked.families.trust.insert(adult, [8, 9]);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(egg(Fox));
    assert!(parked.egg_on_mob(&mut w, &mut actor, 0, 0));
    let kit = parked.entities[1].id;
    parked = reload(&parked);
    parked.restore_local_records(0);
    assert_eq!(parked.families.trust[&kit], [0; 2]);

    actor.journey.dimension = Dimension::Nether;
    let (_, mut nether) =
        arena_in(Dimension::Nether.generator_for(rustcraft_voxel::Generator::CURRENT));
    let mut away = parent(Wolf);
    away.time = away.entities[0].id; // A successful first bone.
    actor.pack.items.belt[0] = Some(Stack::one(352));
    assert!(away.companion_use(&mut nether, point(0, 2), &mut actor, 0, 0));
    assert_ne!(actor.owner, 0);
    for _ in 0..2 {
        parked.restore_local_records(actor.owner);
        parked = reload(&parked);
        assert_eq!(parked.families.trust[&kit], [actor.owner; 2]);
        assert_eq!(parked.families.trust[&adult], [8, 9]);
        assert!(!parked.environment.owner.contains_key(&kit));
    }
}

#[test]
fn kits_trust_the_clicking_player_and_foals_take_the_parents_color() {
    let (_, mut w) = arena();
    let mut fox = parent(Fox);
    fox.entities[0].paint(1);
    fox.families.trust.insert(fox.entities[0].id, [8, 9]);
    let fox = offspring(&mut w, fox, Fox, true);
    assert_eq!(fox.entities[1].form.coat(), 1);
    assert_eq!(fox.families.trust[&fox.entities[0].id], [8, 9]);
    assert_eq!(fox.families.trust[&fox.entities[1].id], [17; 2]);

    let mut horse = parent(Horse);
    horse.entities[0].form = Form::Horse(horses::Coat {
        color: horses::Color::Black,
        marking: horses::Marking::Dots,
    });
    let horse = offspring(&mut w, horse, Horse, false);
    let coat = horse.entities[1].form.horse().unwrap();
    assert_eq!(coat.color, horses::Color::Black);
    assert_eq!(coat.marking, horses::Marking::Plain);
}

#[test]
fn rabbit_eggs_keep_the_parent_coat_even_on_a_regional_breeding_roll() {
    let (_, mut w) = arena();
    for (coat, offhand) in [(1, false), (4, true), (7, false)] {
        let mut life = parent(Rabbit);
        life.entities[0].paint(coat);
        life.time = (0..1024_u64)
            .find(|t| {
                let roll = mix(w.seed() ^ t.rotate_left(29) ^ life.next_id.rotate_left(11));
                (roll >> 1).is_multiple_of(20)
            })
            .unwrap();
        let life = offspring(&mut w, life, Rabbit, offhand);
        let kit = &life.entities[1];
        assert_eq!(kit.form.coat(), coat);
        assert_eq!(kit.killer_rabbit(), coat == 7);
        assert_eq!(
            life.name_for(kit.id),
            (coat == 7).then_some("The Killer Bunny")
        );
    }
}

#[test]
fn mooshroom_egg_offspring_inherit_or_rarely_flip_either_color() {
    let (_, mut w) = arena();
    for color in [0, 1] {
        for flip in [false, true] {
            let mut life = parent(Mooshroom);
            life.entities[0].paint(color);
            life.time = (0..65_536_u64)
                .find(|t| {
                    let roll = mix(w.seed() ^ t.rotate_left(29) ^ life.next_id.rotate_left(11));
                    roll.is_multiple_of(1024) == flip
                })
                .unwrap();
            let life = offspring(&mut w, life, Mooshroom, false);
            assert_eq!(life.entities[0].form.coat(), color);
            assert_eq!(life.entities[1].form.coat(), color ^ u8::from(flip));
        }
    }
}

#[test]
fn size_only_forms_and_forbidden_births_keep_the_egg() {
    let (_, mut w) = arena();
    let mut actor = Explorer::default();
    for kind in [Slime, MagmaCube, WanderingTrader, Frog, Zombie, Fox] {
        let mut life = parent(kind);
        if kind == Zombie {
            life.rules.difficulty = Difficulty::Peaceful;
        }
        if kind == Fox {
            life.entities[0].health = 0;
        }
        actor.pack.items.belt[0] = Some(egg(kind));
        assert!(life.egg_on_mob(&mut w, &mut actor, 0, 0));
        assert_eq!(actor.pack.items.belt[0], Some(egg(kind)), "{kind:?}");
        assert_eq!(life.entities.len(), 1);
    }
}
