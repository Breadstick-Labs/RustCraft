//! Each adult gets its own arena. Keep the expectations separate from
//! spawn and AI dispatch so adding a species requires an explicit decision.
use super::*;
use crate::{progress::Mode, validation::record};
use Creature::*;
use brain::Focus;
use serde_json::json;
mod clearance;
mod direct_meals;
mod displays;
mod egg_use;
mod follow;
mod killer_bunny;
mod operator_monsters;
mod ranch;
mod spawner_cart;
mod water;
mod yields;

const SPECIES: &[Creature] = &[
    Zombie,
    Sheep,
    Cow,
    Pig,
    Chicken,
    Mooshroom,
    Spider,
    Creeper,
    Wolf,
    Squid,
    Villager,
    SnowGolem,
    Skeleton,
    CaveSpider,
    Silverfish,
    Slime,
    Enderman,
    Blaze,
    Ghast,
    Pigman,
    MagmaCube,
    Horse,
    TropicalFish,
    Cod,
    Salmon,
    Pufferfish,
    GlowSquid,
    Bee,
    Husk,
    Stray,
    Bogged,
    Breeze,
];

const HATCHED: &[Creature] = &[HappyGhast, Frog, Sniffer, Turtle];

fn body_kinds() -> impl Iterator<Item = Creature> {
    SPECIES.iter().chain(HATCHED).copied().chain([Shulker])
}

fn has_young_body(kind: Creature) -> bool {
    matches!(
        kind,
        Chicken
            | Sheep
            | Pig
            | Mooshroom
            | Cow
            | Wolf
            | Slime
            | MagmaCube
            | Horse
            | GlowSquid
            | Bee
    ) || HATCHED.contains(&kind)
}

// World ID, starting health and the bounds for an ordinary adult's drops.
// Split creatures have a separate outcome before their smaller forms drop anything.
type DropRange = (u16, u8, u8);
fn expected(kind: Creature) -> (Option<u16>, u16, &'static [DropRange]) {
    const ZOMBIE_DROPS: &[DropRange] = &[
        (265, 0, 1),
        (367, 0, 2),
        (crate::alchemy::CARROT, 0, 1),
        (crate::orchard::POTATO, 0, 1),
    ];
    const ARCHER_DROPS: &[DropRange] = &[
        (261, 0, 1),
        (262, 0, 2),
        (352, 0, 2),
        (crate::alchemy::TIPPED, 0, 1),
    ];
    let (id, hp, drops): (u16, u16, &'static [DropRange]) = match kind {
        Zombie => (54, 20, ZOMBIE_DROPS),
        Sheep => (91, 8, &[(35, 1, 1), (423, 1, 2)]),
        Cow => (92, 10, &[(334, 0, 2), (363, 1, 3)]),
        Pig => (90, 10, &[(319, 1, 3)]),
        Chicken => (93, 4, &[(288, 0, 2), (365, 1, 1)]),
        Mooshroom => (96, 10, &[(334, 0, 2), (363, 1, 3)]),
        Spider => (52, 16, &[(287, 0, 2), (375, 0, 1)]),
        Creeper => (50, 20, &[(289, 0, 2)]),
        Wolf => (95, 8, &[]),
        // Record black dye separately from raw ink. A measured zero for
        // the former drop is different from an item we never sampled.
        Squid => (94, 10, &[(351, 0, 0), (601, 1, 3)]),
        Villager => (120, 20, &[]),
        SnowGolem => (97, 4, &[(332, 0, 15)]),
        Skeleton => (51, 20, &[(261, 0, 1), (262, 0, 2), (352, 0, 2)]),
        CaveSpider => (59, 12, &[(287, 0, 2), (375, 0, 1)]),
        Silverfish => (60, 8, &[]),
        Slime => (55, 16, &[]),
        Enderman => (58, 40, &[(368, 0, 1)]),
        Blaze => (61, 20, &[(369, 0, 1)]),
        Ghast => (56, 10, &[(289, 0, 2), (370, 0, 1)]),
        Pigman => (
            57,
            20,
            &[(266, 0, 1), (283, 0, 1), (367, 0, 1), (371, 0, 1)],
        ),
        MagmaCube => (62, 16, &[(378, 0, 1)]),
        Horse => (100, 30, &[(334, 0, 2)]),
        TropicalFish => (121, 3, &[(351, 0, 1), (515, 1, 1)]),
        Cod => (122, 3, &[(349, 1, 1), (351, 0, 1)]),
        Salmon => (123, 3, &[(351, 0, 1), (516, 1, 1)]),
        Pufferfish => (124, 3, &[(351, 0, 1), (518, 1, 1)]),
        GlowSquid => (125, 10, &[(602, 1, 3)]),
        Bee => (127, 10, &[]),
        Husk => (128, 20, ZOMBIE_DROPS),
        Stray => (129, 20, ARCHER_DROPS),
        Bogged => (130, 16, ARCHER_DROPS),
        Breeze => (131, 30, &[(crate::alchemy::BREEZE_ROD, 1, 2)]),
        // Incubated animals have no legacy spawn ID.
        HappyGhast => return (None, 20, &[]),
        Frog => return (None, 10, &[]),
        Sniffer => return (None, 14, &[]),
        Shulker => return (None, 30, &[(683, 0, 1)]),
        Turtle => return (None, 30, &[(4282, 0, 2)]),
        // Added species have registry keys instead of numeric world IDs.
        // Pack animals use the cap on the inherited health trait.
        Creaking => return (None, 1, &[]),
        ArmorStand => return (None, 20, &[]),
        Rabbit => return (None, 3, &[(411, 1, 1), (415, 0, 1)]),
        Bat | LanternMoth => return (None, 6, &[]),
        Parrot => return (None, 6, &[(288, 1, 2)]),
        Endermite | SulfurCube => return (None, 8, &[]),
        Dolphin => return (None, 10, &[(349, 0, 1)]),
        Cat | Fox | Goat | Ocelot => return (None, 10, &[]),
        Armadillo => return (None, 12, &[]),
        CopperGolem => return (None, 12, &[(605, 1, 3)]),
        Axolotl | Vex => return (None, 14, &[]),
        Nautilus | ZombieNautilus => return (None, 15, &[]),
        SkeletonHorse => return (None, 15, &[(352, 0, 2)]),
        Parched | Piglin => return (None, 16, &[]),
        Allay | Drowned | Mannequin | Panda | Phantom | Strider | WanderingTrader
        | WitherSkeleton => {
            return (None, 20, &[]);
        }
        Evoker | Frostbite | Pillager | Vindicator => return (None, 24, &[]),
        ZombieHorse => return (None, 25, &[(367, 2, 3)]),
        Witch => return (None, 26, &[]),
        Donkey | Llama | Mule | TraderLlama => return (None, 30, &[(334, 0, 2)]),
        Guardian | PolarBear => return (None, 30, &[]),
        Camel | CamelHusk | Illusioner => return (None, 32, &[]),
        Hoglin | Zoglin => return (None, 40, &[]),
        PiglinBrute => return (None, 50, &[]),
        ElderGuardian => return (None, 80, &[]),
        Giant | Ravager => return (None, 100, &[]),
        IronGolem => return (None, 100, &[(265, 3, 5), (250, 0, 2)]),
        Wither => return (None, 300, &[]),
        Warden => return (None, 500, &[]),
    };
    (Some(id), hp, drops)
}

pub(super) fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

#[test]
fn every_registered_body_survives_a_health_round_trip() {
    let mut state = Life::default();
    for &kind in Creature::ALL {
        let (_, hp, _) = expected(kind);
        assert_eq!(kind.max_hp(), hp, "{kind:?}");
        state.entity(point(0, 0), Body::Creature(kind), hp);
        state.entity(point(1, 0), Body::Creature(kind), hp.saturating_sub(1));
    }
    let restored = reload(&state);
    assert_eq!(restored.entities.len(), 2 * Creature::ALL.len());
    for (pair, &kind) in restored
        .entities
        .as_chunks::<2>()
        .0
        .iter()
        .zip(Creature::ALL)
    {
        let (_, hp, _) = expected(kind);
        for (entry, health) in pair.iter().zip([hp, hp.saturating_sub(1)]) {
            assert_eq!(entry.health, health, "{kind:?}");
            assert!(matches!(entry.body, Body::Creature(k) if k == kind));
        }
    }
}

#[test]
fn starting_health_is_consistent_for_every_species() {
    for (index, kind) in body_kinds().enumerate() {
        assert_eq!(index, kind as usize, "{kind:?} missing or reordered");
        let (entity, health, _) = expected(kind);
        assert_eq!(kind.max_hp(), health, "{kind:?}");
        let undead = matches!(kind, Zombie | Skeleton | Pigman | Husk | Stray | Bogged);
        let heal = if undead { 16396 } else { 16389 };
        let mut state = Life::default();
        for starting in [health, health - 2, 0] {
            if kind == Horse {
                // The species cap is attainable. Other horses heal only up
                // to their own inherited maximum.
                let traits = (0..10000)
                    .map(horses::Traits::wild)
                    .find(|t| t.health == health)
                    .unwrap();
                state.horse_arrival(point(0, 0), false, horses::Coat::wild(1), traits);
                state.entities.last_mut().unwrap().health = starting;
            } else {
                state.entity(point(0, 0), Body::Creature(kind), starting);
            }
        }
        for meta in [heal, 16385] {
            state.alchemy.bottles.insert(50, meta);
            let hit = Impact {
                projectile: 50,
                item: 373,
                at: point(0, 0),
                owner: Some(1),
            };
            let rewards = state.alchemy.tick(
                &[hit],
                &mut state.entities,
                &state.environment.owner,
                &state.horses,
            );
            state.alchemy.finish_step(&state.entities, 0);
            assert!(rewards.is_empty());
            state = reload(&state);
            for tick in 1..=50 {
                state.alchemy.tick(
                    &[],
                    &mut state.entities,
                    &state.environment.owner,
                    &state.horses,
                );
                state.alchemy.finish_step(&state.entities, tick);
            }
            assert_eq!(state.entities[0].health, health);
            assert_eq!(
                state.entities[1].health,
                if meta == heal {
                    health
                } else if undead {
                    health - 2
                } else {
                    health - 1
                }
            );
            assert_eq!(state.entities[2].health, 0);
            state.entities[1].health = health - 2;
        }
        let form = match kind {
            Slime | MagmaCube => "large",
            Wolf => "wild",
            Zombie | Pigman => "ordinary",
            _ => "adult",
        };
        record(
            "health",
            format!("{kind:?}"),
            json!({"entity":entity,"health":kind.max_hp(),"form":form,"tested_heal":heal,
                    "after_regeneration":state.entities[0].health,"at_zero":state.entities[2].health}),
        );
    }
}

fn pursues_at_night(kind: Creature) -> bool {
    matches!(
        kind,
        Zombie
            | Spider
            | Creeper
            | Skeleton
            | Stray
            | Husk
            | Bogged
            | Breeze
            | CaveSpider
            | Silverfish
            | Slime
            | Blaze
            | Ghast
            | MagmaCube
    )
}

// A Silverfish can disappear into the stone floor on tick seven, before
// either the wall opens or the spectator enters Survival. Keep the same
// sight lines and rules while giving it no host to burrow into.
fn sight_subject(life: &mut Life, w: &mut World, kind: Creature) -> u64 {
    if kind == Silverfish {
        for x in -4..=4 {
            for z in -4..=4 {
                w.set(x, Y - 1, z, Block::Andesite);
            }
        }
    }
    life.spawn_creature(point(0, 0), kind);
    life.entities[0].id
}

fn targets_player(life: &Life, id: u64) -> bool {
    assert!(
        life.entities.iter().any(|e| e.id == id && e.health > 0),
        "missing sight subject {id} at tick {}",
        life.time
    );
    matches!(life.brains[&id].plan.focus, Some(Focus::Player(70)))
}

#[test]
fn fresh_sight_and_daylight_are_distinct_from_remembering_a_player() {
    for &kind in SPECIES {
        let (mut life, mut w) = arena();
        let (actor, avatar) = player(70, 6);
        let id = sight_subject(&mut life, &mut w, kind);
        let mut day = reload(&life);
        let targets = |life: &Life| targets_player(life, id);
        let wall = |world: &mut World, material| {
            for y in Y..=Y + 6 {
                for z in -4..=4 {
                    world.set(3, y, z, material);
                }
            }
        };
        wall(&mut w, Block::Stone);
        let mut blocked = false;
        for _ in 0..12 {
            life.tick_players(&mut w, [(&actor, &avatar)]);
            blocked |= targets(&life);
        }
        assert!(!blocked, "{kind:?} saw a new player through stone");
        wall(&mut w, Block::Air);
        for _ in 0..9 {
            life.tick_players(&mut w, [(&actor, &avatar)]);
        }
        let after_open = targets(&life);
        let hunter = pursues_at_night(kind);
        assert_eq!(after_open, hunter, "{kind:?} at night after removal");

        day.set_world_time(1000);
        let before = mob(&day, id).health;
        for _ in 0..20 {
            day.tick_players(&mut w, [(&actor, &avatar)]);
        }
        let daylight = targets(&day);
        let lost = before - mob(&day, id).health;
        assert_eq!(
            daylight,
            hunter && !matches!(kind, Spider | CaveSpider),
            "{kind:?} in sun"
        );
        assert_eq!(
            lost,
            u16::from(matches!(kind, Zombie | Skeleton | Bogged | Stray)),
            "{kind:?} under open sky on dry land"
        );
        record(
            "sight",
            format!("{kind:?}"),
            json!({
                "entity":expected(kind).0,"target_behind_stone":blocked,
                "target_after_removal":after_open,"target_in_daylight":daylight,
                "lost_health_in_sun_on_land":lost
            }),
        );
    }
}

#[test]
fn attention_changes_with_the_player_and_survives_a_checkpoint() {
    for &kind in SPECIES {
        // Restore identical generated terrain and active columns so
        // nearby springs have the same deadlines on both timelines.
        let (mut life, mut w) = arena_on(World::new(7));
        let (mut actor, player) = player(70, 6);
        actor.mode = Mode::Creative;
        let id = sight_subject(&mut life, &mut w, kind);
        let targets = |life: &Life| targets_player(life, id);
        for _ in 0..8 {
            life.tick_players(&mut w, [(&actor, &player)]);
            assert!(!targets(&life), "{kind:?} pursued Creative");
        }
        actor.mode = Mode::Survival;
        let mut replay = reload(&life);
        let mut snapshot = Vec::new();
        w.snapshot().write_to(&mut snapshot).unwrap();
        let mut other = World::from_bytes(&snapshot).unwrap();
        for pos in w.loaded_positions() {
            other.column(pos);
        }
        for _ in 0..9 {
            life.tick_players(&mut w, [(&actor, &player)]);
            replay.tick_players(&mut other, [(&actor, &player)]);
        }
        assert_eq!(
            serde_json::to_vec(&life).unwrap(),
            serde_json::to_vec(&replay).unwrap(),
            "{kind:?} replay"
        );
        let pursuit = targets(&life);
        let expected_pursuit = pursues_at_night(kind);
        assert_eq!(pursuit, expected_pursuit, "{kind:?} night");
        let decision = format!("{:?}", life.brains[&id].plan.goal);
        for state in ["creative", "fallen", "ending"] {
            let mut branch = reload(&life);
            let (mut observer, avatar) = super::player(70, 6);
            match state {
                "creative" => observer.mode = Mode::Creative,
                "fallen" => observer.vitals.health = 0,
                _ => observer.journey.ending = crate::encounter::Ending::Reading,
            }
            for _ in 0..9 {
                branch.tick_players(&mut w, [(&observer, &avatar)]);
            }
            assert!(!targets(&branch), "{kind:?} kept targeting {state}");
        }
        life.rules.difficulty = Difficulty::Peaceful;
        life.tick_players(&mut w, [(&actor, &player)]);
        let present = life.entities.iter().any(|e| e.id == id);
        assert_eq!(
            present,
            matches!(
                kind,
                Sheep
                    | Cow
                    | Pig
                    | Chicken
                    | Mooshroom
                    | Wolf
                    | Squid
                    | TropicalFish
                    | Cod
                    | Salmon
                    | Pufferfish
                    | GlowSquid
                    | Bee
                    | Villager
                    | SnowGolem
                    | Horse
            ),
            "{kind:?} peaceful"
        );
        record(
            "mob",
            format!("{kind:?}"),
            json!({"entity":expected(kind).0,"night_goal":decision,
            "targets_survival_at_night":pursuit,"kept_in_peaceful":present,"replay":true}),
        );
    }
}

#[test]
fn each_species_has_a_distinct_outcome_and_only_valid_pickups() {
    let (_, mut w) = arena();
    for &kind in SPECIES {
        let (entity, _, items) = expected(kind);
        let mut bounds = std::collections::BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut split = (u8::MAX, 0);
        let mut sizes = BTreeSet::new();
        const SAMPLES: u64 = 256;
        for time in 0..SAMPLES {
            let mut life = Life {
                time,
                ..Life::default()
            };
            life.entity(point(0, 0), Body::Creature(kind), 1);
            let mut actor = Explorer::default();
            // Even intrinsic armor must still receive a lethal hit.
            actor.pack.items.belt[0] = Some(Stack::one(272));
            let aim = Aim {
                feet: point(0, 2),
                direction: if kind.fish() {
                    [0., -0.6, -0.8]
                } else {
                    [0., -0.5, -0.8660254]
                },
                ..aim(0.)
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Attack));
            assert_eq!(actor.journal.kills, 1, "{kind:?}");
            let mut offspring = 0;
            let mut counts = std::collections::BTreeMap::<_, u16>::new();
            for e in &life.entities {
                match e.body {
                    Body::Drop(stack) => {
                        assert!(stack.valid());
                        seen.insert(stack.id);
                        *counts.entry(stack.id).or_default() += u16::from(stack.count);
                    }
                    Body::Young(small) if kind == small => offspring += 1,
                    other => panic!("{kind:?} left {other:?}"),
                }
            }
            for &(id, _, _) in items {
                let n = counts.get(&id).copied().unwrap_or_default();
                let (min, max) = bounds.entry(id).or_insert((n, n));
                *min = (*min).min(n);
                *max = (*max).max(n);
            }
            split = (split.0.min(offspring), split.1.max(offspring));
            sizes.insert(offspring);
        }
        if matches!(kind, Slime | MagmaCube) {
            assert_eq!(sizes, BTreeSet::from([2, 3, 4]), "{kind:?}");
        } else {
            assert_eq!(sizes, BTreeSet::from([0]), "{kind:?}");
        }
        assert!(
            seen.iter().copied().eq(items
                .iter()
                .filter_map(|&(id, _, max)| (max > 0).then_some(id))),
            "{kind:?}: {seen:?}"
        );
        for &(id, min, max) in items {
            assert_eq!(
                bounds[&id],
                (u16::from(min), u16::from(max)),
                "{kind:?} item {id}"
            );
        }
        record(
            "loot",
            format!("{kind:?}"),
            json!({"entity":entity,"items":seen,"samples":SAMPLES, "bounds":bounds,"offspring":split}),
        );
    }
}

#[test]
fn cooked_loot_and_a_saddle_survive_a_reload_before_the_last_burn_tick() {
    let (_, mut w) = arena();
    for (kind, raw, cooked) in [
        (Cod, 349, 350),
        (Salmon, 516, 517),
        (Chicken, 365, 366),
        (Pig, 319, 320),
        (Cow, 363, 364),
        (Mooshroom, 363, 364),
    ] {
        let mut life = Life {
            time: 19,
            ..Life::default()
        };
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        life.entity(point(0, 0), Body::Creature(kind), 1);
        let id = life.entities[0].id;
        if kind == Pig {
            life.saddles.insert(id, None);
        }
        life.burning.insert(id, 25);
        life = reload(&life);
        for _ in 0..2 {
            life.tick(&mut w, &[point(10, 0)]);
        }
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(stack) => Some(stack.id),
                _ => None,
            })
            .collect();
        assert_eq!(
            drops.iter().filter(|&&id| id == cooked).count(),
            1,
            "{kind:?}"
        );
        assert!(!drops.contains(&raw));
        assert_eq!(
            drops.iter().filter(|&&id| id == 329).count(),
            usize::from(kind == Pig)
        );
        assert!(!life.saddles.contains_key(&id));
        record(
            "cooked",
            format!("{kind:?}"),
            json!({"entity":expected(kind).0,"drops":drops,"cooked":drops.iter().find(|&&id|id==cooked)}),
        );
    }
}

#[test]
fn dragon_crystals_and_the_single_exit_reward_survive_reloading() {
    use crate::dragon::{Dragon, Phase};
    let mut w = World::with_generator(63, Generator::End);
    let mut dragon = Dragon::new(w.seed());
    let health = dragon.health;
    let crystals = dragon.crystals.count_ones();
    assert_eq!((health, crystals), (200, 10));
    for i in 0..10 {
        assert!(dragon.shatter(i));
        assert!(!dragon.shatter(i));
    }
    assert!(dragon.hit(health, true));
    let mut rewards = vec![];
    for tick in 1..=220 {
        if [1, 100, 200, 201].contains(&tick) {
            dragon = serde_json::from_slice(&serde_json::to_vec(&dragon).unwrap()).unwrap();
        }
        let step = dragon.tick(&mut w, &[point(0, 0)]);
        if let Some((_, xp)) = step.experience {
            assert!(!step.changes.is_empty());
            rewards.push((tick, xp));
        }
    }
    assert_eq!(dragon.phase, Phase::Finished);
    assert_eq!(rewards, [(200, 12_000)]);
    record(
        "encounter",
        "Dragon",
        json!({"entity":63,"health":health,"crystals":crystals,"rewards":rewards}),
    );
}

fn near(x: i32) -> Aim {
    Aim {
        feet: point(x, 2),
        direction: [0., -0.5, -0.8660254],
        ..aim(0.)
    }
}

#[test]
fn farm_families_keep_health_color_and_cooldowns_through_a_save() {
    for (kind, food) in [
        (Sheep, 296),
        (Sheep, 124),
        (Cow, 296),
        (Chicken, 684),
        (Chicken, 687),
        (Chicken, 688),
        (Chicken, 295),
        (Chicken, 361),
        (Chicken, 362),
        (Mooshroom, 296),
        (Pig, crate::orchard::BEETROOT),
        (Pig, crate::orchard::POTATO),
        (Pig, 585),
    ] {
        let (mut life, mut w) = arena();
        let (mut farmer, _) = player(1, 0);
        for x in [0, 3] {
            life.entity(point(x, 0), Body::Creature(kind), kind.max_hp());
            if kind == Sheep {
                farmer.pack.items.belt[0] = Some(Stack {
                    meta: 1,
                    ..Stack::one(351)
                });
                life.act(&mut w, &mut farmer, near(x), false, Some(Command::Use));
                assert!(farmer.pack.items.belt[0].is_none());
            }
        }
        farmer.pack.items.belt[0] = Some(Stack {
            count: 3,
            ..Stack::one(food)
        });
        for x in [0, 0, 3, 3] {
            life.act(&mut w, &mut farmer, near(x), false, Some(Command::Use));
            life = reload(&life);
        }
        assert_eq!(farmer.pack.items.belt[0], Some(Stack::one(food)));
        assert_eq!(life.environment.love.len(), 2);
        let fed_at = life.time;
        let love_ticks = life.environment.love[&life.entities[0].id] - fed_at;
        ticks(&mut life, &mut w, point(10, 0), 25);
        life = reload(&life);
        ticks(&mut life, &mut w, point(10, 0), 24);
        assert_eq!(life.entities.len(), 2);
        assert!(life.encounter.view(point(0, 0)).rewards.is_empty());
        // Reuse the same hour, pen and parents. Vary the ID reserved for a
        // newborn without changing how close its parents have walked.
        let before_birth = life.clone();
        let mut rewards = BTreeSet::new();
        for offset in 0..112 {
            life = before_birth.clone();
            life.next_id += offset;
            life.tick(&mut w, &[point(10, 0)]);
            let mut saved = reload(&life);
            let at = saved.entities[2].at;
            assert_eq!(saved.encounter.view(at).rewards, [at]);
            let (mut collector, _) = player(2, 0);
            saved.tick_actor(&mut w, &mut collector, at, false);
            let xp = collector.gear.levels * 7 + collector.gear.progress;
            assert!((1..=7).contains(&xp), "{kind:?} got {xp}");
            rewards.insert(xp);
            let (mut late, _) = player(3, 0);
            let mut restored = reload(&saved);
            restored.tick_actor(&mut w, &mut late, at, false);
            assert_eq!((late.gear.levels, late.gear.progress), (0, 0));
            assert!(restored.encounter.view(at).rewards.is_empty());
        }
        assert_eq!(rewards, (1..=7).collect());
        life = before_birth;
        life.tick(&mut w, &[point(10, 0)]);
        life = reload(&life);
        assert_eq!(life.entities.len(), 3);
        assert!(life.environment.love.is_empty());
        assert_eq!(life.environment.cooldown.len(), 2);
        assert!(
            life.environment
                .cooldown
                .values()
                .all(|&t| t == life.time + 6000)
        );
        let birth_ticks = life.time - fed_at;
        let cooldown = life.environment.cooldown[&life.entities[0].id] - life.time;
        let child = life.entities[2].clone();
        assert!(matches!(child.body,Body::Young(k) if k==kind));
        assert_eq!(child.health, expected(kind).1, "{kind:?}");
        if kind == Pig {
            assert_eq!(child.form.coat(), 0);
            assert!(child.form.voice() < 3);
        } else {
            assert_eq!(
                child.form.coat(),
                if kind == Sheep { 14 } else { 0 },
                "{kind:?}"
            );
        }
        let mut preview = Life::default();
        preview.creature_loot(&child, 0);
        assert!(preview.entities.is_empty(), "{kind:?} young");
        life.entities[2].age = DAY as u32 - 1;
        life.tick(&mut w, &[point(10, 0)]);
        assert!(matches!(mob(&life,child.id).body,Body::Creature(k) if k==kind));
        record(
            "family",
            format!("{kind:?}/{food}"),
            json!({"entity":expected(kind).0,"food":food,
            "health":child.health,"fleece":child.form.coat() | (child.form.voice()<<5),"servings":farmer.journal.used[&food],
            "love_ticks":love_ticks,"birth_ticks":birth_ticks,"cooldown_ticks":cooldown,
            "adult_at":mob(&life,child.id).age,"xp_min":rewards.first(),"xp_max":rewards.last()}),
        );
    }
}

#[test]
fn shorn_sheep_need_a_complete_graze_and_keep_their_dye() {
    for floor in [Block::Grass, Block::Stone] {
        let (mut life, mut w) = arena();
        let (mut farmer, _) = player(1, 0);
        w.set(0, Y - 1, 0, floor);
        let id = add(&mut life, Sheep, 0, 0);
        farmer.pack.items.belt[0] = Some(Stack {
            meta: 1,
            ..Stack::one(351)
        });
        life.act(&mut w, &mut farmer, near(0), false, Some(Command::Use));
        farmer.pack.items.belt[0] = Some(Stack::one(359));
        life.act(&mut w, &mut farmer, near(0), false, Some(Command::Use));
        ticks(&mut life, &mut w, point(9, 0), 12);
        assert_eq!(
            mob(&life, id).form,
            Form::Wool {
                dye: 14,
                shorn: true
            }
        );
        life = reload(&life);
        ticks(&mut life, &mut w, point(9, 0), 55);
        let regrown = floor == Block::Grass;
        assert_eq!(
            mob(&life, id).form,
            Form::Wool {
                dye: 14,
                shorn: !regrown
            },
            "{floor:?}"
        );
        assert_eq!(
            life.entities
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .form
                .shorn(),
            !regrown
        );
        assert_eq!(w.get(0, Y - 1, 0), floor);
        if regrown {
            life.act(&mut w, &mut farmer, near(0), false, Some(Command::Use));
            assert_eq!(farmer.pack.items.belt[0].unwrap().damage(), 2);
            assert_eq!(
                life.entities
                    .iter()
                    .filter(|e| matches!(
                        e.body,
                        Body::Drop(Stack {
                            id: 35,
                            meta: 14,
                            ..
                        })
                    ))
                    .count(),
                2
            );
        }
        record(
            "husbandry",
            format!("sheep/{floor:?}"),
            json!({"entity":91,"regrown":regrown}),
        );
    }
}

#[test]
fn a_wounded_tame_wolf_accepts_visitors_food_but_obeys_only_its_owner() {
    let (mut life, mut w) = arena();
    let (mut owner, _) = player(7, 0);
    let (mut guest, _) = player(4, 0);
    life.entity(point(0, 0), Body::Creature(Wolf), 8);
    let id = life.entities[0].id;
    while !mix(life.time ^ id).is_multiple_of(3) {
        life.time += 1;
    }
    owner.pack.items.belt[0] = Some(Stack::one(352));
    life.act(&mut w, &mut owner, near(0), false, Some(Command::Use));
    assert_eq!(life.environment.owner.get(&id), Some(&7));
    assert_eq!(mob(&life, id).health, 40);
    assert!(life.environment.sitting.contains(&id));
    life.entities[0].health = 10;
    life = reload(&life);
    guest.pack.items.belt[0] = Some(Stack::one(364));
    life.act(&mut w, &mut guest, near(0), false, Some(Command::Use));
    let guest_health = mob(&life, id).health;
    assert_eq!(guest_health, 26);
    assert_eq!(guest.pack.items.belt[0], None);
    owner.pack.items.belt[0] = Some(Stack {
        count: 3,
        ..Stack::one(364)
    });
    for seated in [true, true, false] {
        life.act(&mut w, &mut owner, near(0), false, Some(Command::Use));
        assert_eq!(mob(&life, id).health, 40);
        assert_eq!(life.environment.sitting.contains(&id), seated);
    }
    assert_eq!(
        owner.pack.items.belt[0],
        Some(Stack {
            count: 1,
            ..Stack::one(364)
        })
    );
    record(
        "husbandry",
        "wolf",
        json!({"entity":95,"tamed_health":mob(&life,id).health,"guest_heal":guest_health-10}),
    );
}

#[test]
fn saddling_receives_credit_once_and_mounting_uses_no_saddle() {
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        let (mut life, mut w) = arena();
        let (mut actor, _) = player(7, 0);
        actor.mode = mode;
        actor.pack.items.belt[0] = Some(Stack::one(329));
        life.act(&mut w, &mut actor, near(0), false, Some(Command::Use));
        let rejected = actor.journal.used.get(&329).copied().unwrap_or_default();
        assert_eq!(rejected, 0);
        life.entity(point(0, 0), Body::Creature(Pig), 10);
        life.act(&mut w, &mut actor, near(0), false, Some(Command::Use));
        let hand = actor.pack.items.belt[0].map(|s| s.id);
        let credited = actor.journal.used.get(&329).copied().unwrap_or_default();
        assert_eq!(hand, (mode == Mode::Creative).then_some(329));
        assert_eq!(life.saddles.len(), 1);
        assert_eq!(credited, 1);
        actor.pack.items.belt[0] = Some(Stack::one(329));
        for cmd in [Command::RepeatUse, Command::Use] {
            life.act(&mut w, &mut actor, near(0), false, Some(cmd));
        }
        assert!(actor.mount.is_some());
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(329)));
        let saved: Explorer = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        assert_eq!(saved.journal.used[&329], 1);
        record(
            "use_receipt",
            format!("{mode:?}/saddle/329"),
            json!({
                "hand":hand, "rejected":rejected, "uses":credited, "saved":saved.journal.used[&329]
            }),
        );
    }
}

#[test]
fn saddles_are_recovered_once_when_a_pig_is_lost() {
    let (mut life, mut w) = arena();
    let (mut actor, _) = player(7, 0);
    life.entity(point(0, 0), Body::Creature(Pig), 1);
    actor.pack.items.belt[0] = Some(Stack::one(329));
    life.act(&mut w, &mut actor, near(0), false, Some(Command::Use));
    assert!(actor.pack.items.belt[0].is_none());
    life = reload(&life);
    life.act(&mut w, &mut actor, near(0), false, Some(Command::Attack));
    life.tick(&mut w, &[point(12, 0)]);
    assert!(life.saddles.is_empty());
    let recovered = life
        .entities
        .iter()
        .filter(|e| {
            matches!(
                e.body,
                Body::Drop(Stack {
                    id: 329,
                    count: 1,
                    ..
                })
            )
        })
        .count();
    assert_eq!(recovered, 1);
    record(
        "husbandry",
        "saddle",
        json!({"entity":90,"recovered":recovered}),
    );
}
