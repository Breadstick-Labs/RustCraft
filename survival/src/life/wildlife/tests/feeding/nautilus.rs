use super::*;
use crate::{fish, travel::Dimension};
use Creature::Nautilus;
mod ride;
mod tack;

fn pool() -> (Life, World) {
    let (life, mut w) = arena();
    for x in -4..=6 {
        for z in -6..=1 {
            for y in Y..=Y + 2 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    (life, w)
}

fn keeper(owner: u64, x: i32) -> (Explorer, Player) {
    let (actor, mut p) = player(owner, x);
    p.yaw = 0.;
    p.pitch = -0.55;
    (actor, p)
}

#[test]
fn clicking_a_wild_nautilus_keeps_only_that_animal_without_claiming_it() {
    for body in [
        Body::Creature(Nautilus),
        Body::Young(Nautilus),
        Body::Creature(Creature::ZombieNautilus),
    ] {
        for item in [None, Some(296), Some(420)] {
            let (mut life, mut w) = pool();
            let (mut a, p) = keeper(29, 0);
            let kind = match body {
                Body::Creature(k) | Body::Young(k) => k,
                _ => unreachable!(),
            };
            for x in [0, 4] {
                life.admit_natural(&w, point(x, -2), kind, 1);
            }
            life.entities[0].body = body;
            w.set(0, Y + 1, -1, Block::Stone);
            point_use(&mut life, &mut w, &mut a, &p);
            assert_eq!(life.wild_since.len(), 2);
            w.set(0, Y + 1, -1, Block::Water);

            a.pack.items.belt[0] = item.map(Stack::one);
            point_use(&mut life, &mut w, &mut a, &p);
            assert!(!life.wild_since.contains_key(&1), "{body:?} {item:?}");
            assert!(life.wild_since.contains_key(&2));
            if item == Some(420) {
                assert!(a.pack.items.belt[0].is_none());
                assert_eq!(life.leads.len(), 1);
                point_use(&mut life, &mut w, &mut a, &p);
                assert!(life.leads.is_empty());
            } else {
                assert_eq!(a.pack.items.belt[0], item.map(Stack::one));
            }
            assert!(life.environment.owner.is_empty());
            assert!(life.horses.is_empty());
            life = reload(&life);
            life.retire_wildlife(&w, &[Observer::at(point(150, 0))]);
            assert!(life.entities.iter().any(|e| e.id == 1));
            assert!(!life.entities.iter().any(|e| e.id == 2));
        }
    }
}

#[test]
fn a_kept_nautilus_no_longer_uses_a_wild_water_slot() {
    use spawn::{Area, Category};
    let (mut life, mut w) = pool();
    let (mut a, p) = keeper(29, 0);
    let players = [p.feet];
    let area = Area::new(&w, &players);
    for x in 0..area.limit(Category::Squid) {
        life.admit_natural(&w, point(x as i32, -2), Nautilus, 1);
    }
    let site = [0, Y, -5];
    assert!(!area.room(&life, &w, site, Category::Squid));
    point_use(&mut life, &mut w, &mut a, &p);
    assert!(area.room(&life, &w, site, Category::Squid));
}

#[test]
fn taming_requires_a_puffer_and_a_second_keeper_cannot_claim_the_shelled_pet() {
    let (mut life, mut w) = pool();
    life.entity(point(0, -2), Body::Creature(Nautilus), 15);
    let id = life.next_id;
    life.wild_since.insert(id, 0);
    let (mut a, p) = keeper(0, 0);
    for held in [349, fish::COD_BUCKET, fish::REEF, 326] {
        assert_eq!(life.feeding_target(&mut w, &p, None, held), None);
        a.pack.items.belt[0] = Some(Stack::one(held));
        assert!(!life.pet_use(&mut a, 0, 0, held));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(held)));
    }
    for success in [false, true] {
        while mix(life.time ^ id).is_multiple_of(3) != success {
            life.time += 1;
        }
        let held = if success {
            fish::PUFFER
        } else {
            fish::PUFFER_BUCKET
        };
        assert_eq!(life.feeding_target(&mut w, &p, None, held), Some(Nautilus));
        a.pack.items.belt[0] = Some(Stack::one(held));
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(a.pack.items.belt[0], (!success).then_some(Stack::one(326)));
        assert_eq!(a.journal.has(crate::progress::Goal::Tame), success);
        assert_eq!(
            a.interaction.message(life.time),
            Some(if success {
                Feedback::Tamed
            } else {
                Feedback::Taming
            })
        );
        assert!(life.environment.love.is_empty());
        assert_eq!(life.environment.owner.contains_key(&id), success);
        assert_eq!(life.visible(p.feet)[0].bonded(), success);
        life = reload(&life);
        a = reload(&a);
    }
    assert_ne!(a.owner, 0);
    assert_eq!(life.environment.owner[&id], a.owner);
    assert!(!life.wild_since.contains_key(&id));
    assert_eq!(life.feeding_target(&mut w, &p, None, 349), Some(Nautilus));

    let (mut other, _) = keeper(a.owner.wrapping_add(1), 0);
    other.pack.items.belt[0] = Some(Stack::one(fish::PUFFER_BUCKET));
    point_use(&mut life, &mut w, &mut other, &p);
    assert_eq!(other.interaction.message(life.time), Some(Feedback::Fed));
    assert_eq!(other.pack.items.belt[0], Some(Stack::one(326)));
    for held in [fish::PUFFER, 351] {
        other.pack.items.belt[0] = Some(Stack::one(held));
        point_use(&mut life, &mut w, &mut other, &p);
        assert_eq!(other.pack.items.belt[0], Some(Stack::one(held)));
    }
    let restored: Life = reload(&life);
    assert!(restored.visible(p.feet)[0].bonded());
    assert_eq!(restored.environment.owner[&id], a.owner);
    assert_eq!(restored.environment.love[&id], restored.time + 600);
    assert!(!restored.saddles.contains_key(&id));
    assert!(!restored.environment.sitting.contains(&id));
}

#[test]
fn a_visit_heals_the_adult_before_breeding_but_advances_the_juvenile() {
    let (mut life, mut w) = pool();
    let (mut a, p) = keeper(29, 0);
    life.entity(point(0, -2), Body::Creature(Nautilus), 2);
    let id = life.next_id;
    life.environment.owner.insert(id, 17);
    for (held, healing) in [
        (349, 4),
        (350, 10),
        (fish::RAW_SALMON, 4),
        (fish::COOKED_SALMON, 12),
        (fish::REEF, 2),
        (fish::PUFFER, 2),
        (fish::COD_BUCKET, 4),
        (fish::SALMON_BUCKET, 4),
        (fish::REEF_BUCKET, 2),
        (fish::PUFFER_BUCKET, 2),
    ] {
        life.entities[0].health = 2;
        a.pack.items.belt[0] = Some(Stack::one(held));
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(
            a.interaction.message(life.time),
            Some(Feedback::Healed),
            "{held}"
        );
        assert_eq!(life.entities[0].health, 2 + healing);
        assert_eq!(
            a.pack.items.belt[0],
            (held >= fish::REEF_BUCKET).then_some(Stack::one(326))
        );
        assert!(life.environment.love.is_empty());
        assert_eq!(life.environment.owner[&id], 17);
    }
    life.entities[0].body = Body::Young(Nautilus);
    life.entities[0].health = 2;
    a.pack.items.belt[0] = stack(350, 2);
    point_use(&mut life, &mut w, &mut a, &p);
    assert_eq!(life.entities[0].health, 2);
    assert_eq!(life.entities[0].age, 2400);
    assert!(life.environment.love.is_empty());
    life.flowers.restore_lock(id);
    life = reload(&life);
    point_use(&mut life, &mut w, &mut a, &p);
    assert_eq!(life.entities[0].age, 2400);
    assert_eq!(a.pack.items.belt[0], stack(350, 1));
    assert!(Creature::ZombieNautilus.accepts_food(fish::PUFFER));
}

#[test]
fn named_fish_return_one_water_bucket_even_to_a_full_pack_and_cannot_be_reused() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut life, mut w) = pool();
        let (mut a, p) = keeper(19, 0);
        a.mode = mode;
        life.entity(point(0, -2), Body::Creature(Nautilus), 15);
        let id = life.next_id;
        life.environment.owner.insert(id, a.owner);
        let bucket = fish::Fish::Cod.bucket(2).unwrap();
        let tagged = life
            .library
            .seal_pond(&w, bucket, TagName::new("Blue").unwrap())
            .unwrap();
        let forged = tagged.with_pond_ticket(tagged.pond_ticket().unwrap() + 4);
        a.pack.items.belt.fill(Some(Stack::one(1)));
        a.pack.items.bag.fill(Some(Stack::one(1)));
        a.pack.items.belt[0] = Some(forged);
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(a.pack.items.belt[0], Some(forged));
        assert!(life.environment.love.is_empty());
        assert!(life.exact_home(tagged));
        a.pack.items.belt[0] = Some(tagged);
        life = reload(&life);
        a = reload(&a);
        assert!(Life::valid_books([(Dimension::Overworld, &life)], [&a]));
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
        assert!(!life.exact_home(tagged));
        assert!(Life::valid_books([(Dimension::Overworld, &life)], [&a]));
        assert!(life.environment.love.remove(&id).is_some());
        a.pack.items.belt[0] = Some(tagged);
        point_use(&mut life, &mut w, &mut a, &p);
        assert!(life.environment.love.is_empty());
        assert_eq!(a.pack.items.belt[0], Some(tagged));
        a.pack.items.belt[0] = Some(bucket);
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(
            a.pack.items.belt[0],
            Some(if mode == Mode::Creative {
                bucket
            } else {
                Stack::one(326)
            })
        );
        assert!(life.environment.love.contains_key(&id));
    }
}

#[test]
fn only_two_tamed_healthy_adults_can_start_courting() {
    let (mut life, mut w) = pool();
    for x in [0, 3] {
        life.entity(point(x, -2), Body::Creature(Nautilus), 15);
        life.environment.owner.insert(life.next_id, 11);
        life.environment.love.insert(life.next_id, 600);
    }
    let [left, right] = [life.entities[0].id, life.entities[1].id];
    for case in [
        "wild", "hurt", "young", "cooldown", "missing", "dry", "ready",
    ] {
        let mut l = life.clone();
        match case {
            "wild" => {
                l.environment.owner.remove(&left);
                l.environment.owner.remove(&right);
            }
            "hurt" => l.entities[0].health = 14,
            "young" => l.entities[1].body = Body::Young(Nautilus),
            "cooldown" => {
                l.environment.cooldown.insert(right, 60);
            }
            "missing" => {
                l.environment.love.remove(&left);
            }
            "dry" => l.entities[1].at[1] += 3.,
            "ready" => {}
            _ => unreachable!(),
        }
        for mut candidate in [l.clone(), reload(&l)] {
            candidate.tick(&mut w, &[point(0, 0)]);
            for id in [left, right] {
                assert_eq!(
                    candidate.brains[&id].plan.goal == Goal::Court,
                    case == "ready",
                    "{case} {id}"
                );
            }
            if case == "ready" {
                for id in [left, right] {
                    assert_eq!(
                        mob(&candidate, id).at[1],
                        Y as f32,
                        "level courtship stays submerged"
                    );
                }
            }
        }
    }
}

#[test]
fn a_saved_pair_with_two_owners_has_one_bonded_youngster_underwater() {
    let (mut life, mut w) = pool();
    let (mut a, p) = keeper(17, 0);
    let (mut b, q) = keeper(21, 4);
    for (keeper, player, x) in [(&mut a, &p, 0), (&mut b, &q, 4)] {
        life.entity(point(x, -2), Body::Creature(Nautilus), 15);
        life.environment.owner.insert(life.next_id, keeper.owner);
        keeper.pack.items.belt[0] = Some(Stack::one(fish::PUFFER));
        point_use(&mut life, &mut w, keeper, player);
        assert_eq!(keeper.pack.items.belt[0], None);
    }
    let [left, right] = [life.entities[0].id, life.entities[1].id];
    assert_eq!(life.environment.love.len(), 2);
    for t in 1..=50 {
        life.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        if t == 20 {
            assert!(mob(&life, left).at[0] > 1.);
            assert!(mob(&life, right).at[0] < 4.);
            assert!(dist(mob(&life, left).at, mob(&life, right).at) >= 0.875 * 0.875);
            life = reload(&life);
            life.entities.reverse();
        }
        assert_eq!(life.entities.len(), if t == 50 { 3 } else { 2 });
    }
    let child = life.entities[2].id;
    for owner in [a.owner, b.owner] {
        assert!(life.families.take_birth(owner));
    }
    let mut life: Life = reload(&life);
    for id in [left, right] {
        assert_eq!(life.environment.cooldown[&id], 6050);
        assert!(!life.environment.love.contains_key(&id));
    }
    let young = mob(&life, child);
    assert!(matches!(young.body, Body::Young(Nautilus)));
    assert_eq!((young.health, young.age), (15, 0));
    assert_eq!(young.at[1], Y as f32);
    assert!(w.loaded_block(cell(young.at)).is_some_and(terrain::water));
    assert_eq!(life.environment.owner[&child], a.owner);
    assert!(!life.wild_since.contains_key(&child));
    for viewer in [p.feet, q.feet] {
        let visible = life.visible(viewer);
        let child = visible.iter().find(|e| e.id == child).unwrap();
        assert!(child.bonded() && matches!(child.body, Body::Young(Nautilus)));
        assert_eq!(child.collision_body().unwrap().height(), 0.475);
    }
    let i = life.entities.iter().position(|e| e.id == left).unwrap();
    a.pack.items.belt[0] = Some(Stack::one(fish::SALMON_BUCKET));
    assert!(life.pet_use(&mut a, 0, i, fish::SALMON_BUCKET));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(fish::SALMON_BUCKET)));
    assert!(life.environment.love.is_empty());
    life.entities[2].age = 23999;
    life = reload(&life);
    life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    let grown = mob(&life, child);
    assert!(matches!(grown.body, Body::Creature(Nautilus)));
    assert_eq!(grown.collision_body().unwrap().height(), 0.95);
    assert_eq!(life.environment.owner[&child], a.owner);
    assert_eq!(life.entities.len(), 3);
}

fn angled_pair(dx: i32, dy: f32, dz: i32) {
    let (mut life, mut w) = pool();
    let (a, p) = keeper(91, 0);
    let (b, mut q) = keeper(17, dx);
    q.feet[1] += dy;
    q.feet[2] += dz as f32;
    for (keeper, player) in [(&a, &p), (&b, &q)] {
        let mut at = player.feet;
        at[2] -= 2.;
        life.entity(at, Body::Creature(Nautilus), 15);
        life.environment.owner.insert(life.next_id, keeper.owner);
        life.environment.love.insert(life.next_id, 600);
    }
    let columns = w.loaded_count();
    let mut result = None;
    for replay in [false, true] {
        let mut pair = life.clone();
        for t in 1..=50 {
            if replay && [10, 20, 49, 50].contains(&t) {
                pair = reload(&pair);
                pair.entities.reverse();
            }
            pair.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            for (i, e) in pair.entities.iter().enumerate() {
                for other in &pair.entities[i + 1..] {
                    assert!(
                        !e.collision_body()
                            .unwrap()
                            .overlaps(other.collision_body().unwrap()),
                        "t={t} {:?} {:?}",
                        e.at,
                        other.at
                    );
                }
            }
            assert_eq!(
                pair.entities.len(),
                if t == 50 { 3 } else { 2 },
                "t={t} {dx} {dy} {dz}"
            );
        }
        pair = reload(&pair);
        pair.entities.sort_by_key(|e| e.id);
        let child = &pair.entities[2];
        assert!(matches!(child.body, Body::Young(Nautilus)));
        assert!(w.loaded_block(cell(child.at)).is_some_and(terrain::water));
        assert_eq!(pair.environment.owner[&child.id], 91);
        let sites = pair.entities.iter().map(|e| e.at).collect::<Vec<_>>();
        assert_eq!(&sites, result.get_or_insert(sites.clone()));
        assert_eq!(w.loaded_count(), columns);
    }
}

#[test]
fn a_diagonal_pair_has_a_clear_underwater_birth_site() {
    angled_pair(3, 0., -3);
    angled_pair(-3, 0., -3);
}

#[test]
fn converging_swimmers_keep_their_bodies_apart_across_depths() {
    angled_pair(3, 1., -3);
    angled_pair(2, 2., -2);
    angled_pair(0, 2., 0);
}

#[test]
fn diagonal_birth_sites_stay_in_water_and_leave_axolotl_sites_unchanged() {
    let (life, mut w) = pool();
    for x in -1..=1 {
        for z in -1..=1 {
            if x == 0 || z == 0 {
                w.set(x, Y, z, Block::Air);
            }
        }
    }
    let young = Mob::unowned(Nautilus, point(0, 0), true);
    assert!(
        life.pond_baby_site(&mut w, Mob::unowned(Creature::Axolotl, young.at, true))
            .is_none()
    );
    let at = life
        .pond_baby_site(&mut w, young)
        .expect("available diagonal");
    assert_eq!(dist(at, young.at), 2.);
    for x in [-1, 1] {
        for z in [-1, 1] {
            w.set(x, Y, z, Block::Stone);
        }
    }
    assert!(life.pond_baby_site(&mut w, young).is_none());
}

#[test]
fn zombie_nautilus_keeps_its_coat_and_bond_but_never_produces_offspring() {
    let (mut life, mut w) = pool();
    for (x, coat) in [(0, 0), (4, 1)] {
        let (mut a, p) = keeper(17, x);
        life.entity(point(x, -2), Body::Creature(Creature::ZombieNautilus), 2);
        let id = life.next_id;
        life.entities.last_mut().unwrap().paint(coat);
        while !mix(life.time ^ id).is_multiple_of(3) {
            life.time += 1;
        }
        a.pack.items.belt[0] = Some(Stack::one(fish::PUFFER_BUCKET));
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
        assert_eq!(life.environment.owner.get(&id), Some(&a.owner));
        let (mut guest, _) = keeper(38, x);
        for (item, hp) in [(349, 6), (350, 15), (fish::COD_BUCKET, 15)] {
            guest.pack.items.belt[0] = Some(Stack::one(item));
            point_use(&mut life, &mut w, &mut guest, &p);
            assert_eq!(mob(&life, id).health, hp);
            assert_eq!(
                guest.pack.items.belt[0],
                (item == fish::COD_BUCKET).then_some(Stack::one(326))
            );
            assert_eq!(life.environment.owner[&id], a.owner);
        }
        life = reload(&life);
        let seen = life.visible(p.feet);
        let e = seen.iter().find(|e| e.id == id).unwrap();
        assert!(e.bonded());
        assert_eq!(e.form.coat(), coat);
    }
    assert_eq!(life.environment.love.len(), 2);
    ticks(&mut life, &mut w, point(0, 0), 60);
    assert_eq!(life.entities.len(), 2);
    assert!(life.environment.cooldown.is_empty());
}

#[test]
fn only_living_nautiluses_dry_out_after_319_active_ticks() {
    let (mut life, mut w) = arena();
    for (x, body) in [
        (0, Body::Creature(Nautilus)),
        (2, Body::Young(Nautilus)),
        (4, Body::Creature(Creature::ZombieNautilus)),
    ] {
        life.entity(point(x, -2), body, 15);
    }
    let viewer = point(0, 0);
    let hp = |life: &Life| life.entities.iter().map(|e| e.health).collect::<Vec<_>>();
    ticks(&mut life, &mut w, viewer, 319);
    assert_eq!(hp(&life), [15, 15, 15]);
    life = reload(&life);
    for _ in 0..25 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(hp(&life), [15, 15, 15]);
    life.tick(&mut w, &[viewer, viewer]);
    assert_eq!(hp(&life), [13, 13, 15]);
    w.set(2, Y, -2, Block::Water);
    ticks(&mut life, &mut w, viewer, 20);
    assert_eq!(hp(&life), [11, 13, 15]);
}
