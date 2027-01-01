use super::*;

const SEED: u64 = 3_905_553;
const ORIGIN: Cell = [-72, 43, -200];
const SENTRY: Cell = [-86, 44, -209];

fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

fn visit(w: &mut World, [x, _, z]: Cell) {
    for a in [x - 16, x, x + 16] {
        for b in [z - 16, z, z + 16] {
            w.column(ChunkPos::at(a, b));
        }
    }
}

#[test]
fn each_pool_uses_the_entries_that_match_its_connector() {
    use BastionPool::*;
    for (pool, expected) in [
        (Brute, [30, 0, 0, 0]),
        (Melee, [25, 5, 0, 0]),
        (General, [3, 12, 12, 3]),
    ] {
        let mut counts = [0; 4];
        for n in 0..30 {
            counts[match guard(pool, n) {
                Some((PiglinBrute, GoldenAxe)) => 0,
                Some((Piglin, GoldenSword)) => 1,
                Some((Piglin, Crossbow)) => 2,
                None => 3,
                other => panic!("{other:?}"),
            }] += 1;
        }
        assert_eq!(counts, expected);
    }
}

#[test]
fn four_orientations_get_adult_guards_with_axes_and_mixed_weapons() {
    let mut enchanted = 0;
    for origin in [ORIGIN, [-328, 36, 696], [216, 35, -248], [536, 50, -168]] {
        let mut w = World::with_generator(SEED, Generator::RegionalNether);
        visit(&mut w, origin);
        let mut l = Life {
            time: 3_600_000,
            ..Life::default()
        };
        l.rules.difficulty = Difficulty::Hard;
        let feet = above(base(origin), 8.);
        l.bastion_residents(&w, feet, &[feet]);
        l = reload(&l);
        assert!(l.valid_scavengers());
        let mut axes = 0;
        for e in &l.entities {
            assert_eq!(w.loaded_block(cell(e.at)), Some(Block::Air));
            match (e.body, e.weapon()) {
                (Body::Creature(PiglinBrute), GoldenAxe) => {
                    axes += 1;
                    assert!(l.recovery.worn_hand(e.id).is_none());
                    assert!((0..4).all(|i| e.kit.armor(i) == ArmorMaterial::None));
                }
                (Body::Creature(Piglin), GoldenSword | Crossbow) => {
                    if let Some(item) = l.recovery.worn_hand(e.id) {
                        assert_ne!(item.spells().0, 0);
                        enchanted += 1;
                    }
                }
                other => panic!("{origin:?} {other:?}"),
            }
        }
        assert!(axes >= 2, "{origin:?} {axes}");
        assert_eq!(l.sentries.residents.len(), l.entities.len());
        assert_eq!(w.loaded_count(), 9);
        if origin == ORIGIN {
            let sentry = l
                .entities
                .iter()
                .find(|e| cell(e.at) == [-63, 44, -216])
                .unwrap();
            assert_eq!(sentry.weapon(), Crossbow);
            assert!(sentry.kit.left_handed());
            assert_eq!(sentry.kit.armor(3), ArmorMaterial::Gold);
        }
        if origin == [-328, 36, 696] {
            assert_eq!(w.loaded_block([-328, 32, 694]), Some(Block::Lava));
            assert!(!l.entities.iter().any(|e| cell(e.at) == [-328, 33, 694]));
        }
    }
    assert!(enchanted > 0);
}

#[test]
fn only_template_vaults_get_guards_in_older_worlds() {
    use Generator::*;
    for layout in [
        NaturalNether,
        CagesNether,
        TallNether,
        NetherOres,
        RegionalNether,
        NetherLandmarks,
        RegionalNetherWilderness,
    ] {
        let mut w = World::with_generator(SEED, layout);
        w.block_state(SENTRY);
        let mut l = Life::default();
        let feet = base(ORIGIN);
        l.bastion_residents(&w, feet, &[feet]);
        assert_eq!(
            l.entities.len(),
            usize::from(!matches!(
                layout,
                NetherLandmarks | RegionalNetherWilderness
            )),
            "{layout:?}"
        );
        assert_eq!(w.loaded_count(), 1);
    }
}

#[test]
fn a_blocked_post_retries_without_loading_its_neighbors_or_rerolling_its_guard() {
    let mut w = World::with_generator(SEED, Generator::RegionalNether);
    let mut l = Life::default();
    let feet = base(ORIGIN);
    let approach = |l: &mut Life, w: &World, p| l.bastion_residents(w, p, &[p]);
    approach(&mut l, &w, feet);
    assert!(l.sentries.occupied.is_empty());
    assert_eq!(w.loaded_count(), 0);
    let [x, y, z] = SENTRY;
    assert_eq!(w.block_state(SENTRY), Block::Air);
    let mut direct = Life::default();
    approach(&mut direct, &w, feet);
    assert_eq!(direct.entities.len(), 1);
    approach(&mut l, &w, above(base(SENTRY), ACTIVE_RADIUS + 0.01));
    for (h, b) in [
        (y - 1, Block::Lava),
        (y - 1, Block::Air),
        (y, Block::GlassPane),
        (y + 1, Block::Stone),
    ] {
        let old = w.block_state([x, h, z]);
        w.set(x, h, z, b);
        approach(&mut l, &w, feet);
        w.set(x, h, z, old);
    }
    l.bastion_residents(&w, feet, &[feet, base(SENTRY)]);
    l.spawn_creature(base(SENTRY), Creature::Cow);
    approach(&mut l, &w, feet);
    assert!(l.sentries.occupied.is_empty());
    l.entities.clear();
    l = reload(&l);
    approach(&mut l, &w, above(base(SENTRY), ACTIVE_RADIUS));
    assert_eq!(l.entities.len(), 1);
    let e = &l.entities[0];
    assert_eq!(
        (e.at, e.weapon(), e.kit),
        (base(SENTRY), GoldenAxe, direct.entities[0].kit)
    );
    assert_eq!(w.loaded_count(), 1);
    visit(&mut w, ORIGIN);
    approach(&mut l, &w, feet);
    assert!(l.sentries.residents.len() > 1);
    assert_eq!(
        l.entities.iter().filter(|e| e.at == base(SENTRY)).count(),
        1
    );
}

#[test]
fn disabled_defers_while_peaceful_and_death_consume_guards_on_shared_visits() {
    let mut w = World::with_generator(SEED, Generator::RegionalNether);
    visit(&mut w, ORIGIN);
    let feet = base(ORIGIN);
    for difficulty in [
        Difficulty::Peaceful,
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
    ] {
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.rules.difficulty = difficulty;
        let players = [feet, above(feet, 2.)];
        l.tick(&mut w, &players);
        assert!(l.sentries.occupied.is_empty());
        l = reload(&l);
        l.rules.spawn_monsters = true;
        l.time = 19;
        l.tick(&mut w, &players);
        let stamps = l.sentries.occupied.clone();
        assert!(stamps.contains(&SENTRY));
        let ids = l.sentries.residents.clone();
        let mut piglins: BTreeSet<_> = l
            .entities
            .iter()
            .filter(|e| ids.contains(&e.id) && matches!(e.body, Body::Creature(Piglin)))
            .map(|e| e.id)
            .collect();
        assert!(!piglins.is_empty());
        assert_eq!(piglins == ids, difficulty == Difficulty::Peaceful);
        assert!(ids.iter().all(|id| !l.wild_since.contains_key(id)));
        l = reload(&l);
        l.spawn_near(&mut w, &[players[1], feet]);
        assert_eq!(l.sentries.residents, ids);
        if difficulty == Difficulty::Normal {
            l.entities.retain(|e| !ids.contains(&e.id));
            piglins.clear();
        } else {
            l.rules.difficulty = Difficulty::Peaceful;
        }
        l.tick(&mut w, &players);
        let survivors: BTreeSet<_> = l
            .entities
            .iter()
            .map(|e| e.id)
            .filter(|id| ids.contains(id))
            .collect();
        assert_eq!(survivors, piglins);
        l = reload(&l);
        l.rules.difficulty = Difficulty::Hard;
        // Resident IDs are pruned on the next population tick. The marker
        // must already prevent replacement before that cleanup runs.
        l.time = 39;
        l.tick(&mut w, &players);
        assert_eq!(l.sentries.residents, piglins);
        assert_eq!(l.sentries.occupied, stamps);
    }
}

#[test]
fn world_capacity_is_shared_but_guards_do_not_reduce_the_natural_cap() {
    let mut w = World::with_generator(SEED, Generator::RegionalNether);
    w.block_state(SENTRY);
    let mut l = Life::default();
    let players = [base([-84, 44, -209])];
    for _ in 0..256 {
        l.spawn_creature(players[0], Creature::Pigman);
    }
    l.bastion_residents(&w, players[0], &players);
    assert!(l.sentries.occupied.is_empty());
    l.entities.truncate(69);
    l.bastion_residents(&w, players[0], &players);
    l = reload(&l);
    assert_eq!(l.sentries.residents.len(), 1);
    let area = spawn::Area::new(&w, &players);
    let room = |l: &Life| area.room(l, &w, SENTRY, spawn::Category::Monster);
    assert!(room(&l));
    l.spawn_creature(players[0], Piglin);
    assert!(!room(&l));
}
