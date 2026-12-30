use super::*;
use Creature::*;

const AT: Cell = [0, 116, 0];
const P: Point = [0.5, 116., 0.5];

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

fn drops(life: &Life, item: Stack) -> usize {
    life.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Drop(s) if s == item))
        .count()
}

fn allow_pickup(life: &mut Life, kind: Creature) {
    life.recovery
        .roll_scavenger(life.next_id, kind, 7, Difficulty::Hard, 3_600_000);
}

#[test]
fn a_dispenser_requires_pickup_rights_and_returns_each_worn_piece_once() {
    let mut world = World::new(7);
    let pieces = [
        Stack {
            meta: 12,
            ..Stack::one(306)
        },
        Stack::one(726)
            .with_trim(crate::trim::TIDE, Stack::one(266))
            .unwrap(),
        Stack::one(300),
        Stack::one(313),
    ];
    for (kind, patient, young) in [
        (Zombie, false, true),
        (Skeleton, false, false),
        (Zombie, true, false),
    ] {
        let mut life = Life::default();
        life.rules.mob_griefing = false;
        life.rules.difficulty = Difficulty::Hard;
        life.entity(
            P,
            if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            },
            20,
        );
        let id = life.next_id;
        life.wild_since.insert(id, 0);
        if patient {
            life.entities[0].form =
                Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
            assert!(!life.dispense_resident(&World::new(1), AT, pieces[0]));
        } else {
            assert!(!life.dispense_resident(&world, AT, pieces[0]));
            allow_pickup(&mut life, kind);
        }
        assert!(life.wild_since.contains_key(&id));
        for piece in pieces {
            assert!(life.dispense_resident(&world, AT, piece));
        }
        assert!(!life.dispense_resident(&world, AT, Stack::one(310)));
        let mut life = reload(&life);
        assert!(life.valid_patients() && life.valid_scavengers());
        assert!(!life.wild_since.contains_key(&id));
        let view = life.visible(P);
        let village = life.village_view(P, 53, &view);
        assert!(village.valid() && village.equipment_matches(&view));
        assert_eq!(village.trims_for(id)[1], pieces[1].worn_appearance());
        let victim = life.entities.remove(0);
        life.finish_creature(&mut world, victim, 0);
        assert_eq!(life.recovery.acquired_stacks().count(), 0);
        for piece in pieces {
            assert_eq!(drops(&life, piece), 1);
        }
    }
}

#[test]
fn sections_then_residents_and_vacancies_decide_between_stands_and_undead() {
    let world = World::new(7);
    let mut life = Life::default();
    life.entity(P, Body::Creature(ArmorStand), ArmorStand.max_hp());
    life.entities[0].form = Form::Display {
        pose: form::DisplayPose::Standing,
        yaw: 0,
    };
    let stand = life.next_id;
    life.entity([-0.1, 116., 0.5], Body::Creature(Husk), 20);
    allow_pickup(&mut life, Husk);
    let mob = life.next_id;
    // The husk's center is in the preceding section. Its generated helmet
    // blocks a better helmet, but the chest slot still precedes the stand.
    life.entities[1].kit = life.entities[1].kit.with_armor(0, ArmorMaterial::Leather);
    assert!(life.dispense_resident(&world, AT, Stack::one(310)));
    assert!(life.dispense_resident(&world, AT, Stack::one(307)));
    assert_eq!(life.displays[&stand].appearance().armor, [310, 0, 0, 0]);
    assert!(life.recovery.acquired_slot(mob, 2));
    assert!(!life.recovery.acquired_slot(mob, 1));
    life.entities[1].at = P;
    life.entities.reverse();
    assert!(life.dispense_resident(&world, AT, Stack::one(312)));
    assert!(life.dispense_resident(&world, AT, Stack::one(308)));
    assert_eq!(life.displays[&stand].appearance().armor, [310, 0, 312, 0]);
    assert!(life.recovery.acquired_slot(mob, 3));
    assert!(!life.dispense_resident(&world, AT, Stack::one(316)));
    assert!(life.valid_scavengers());
}

#[test]
fn a_dispenser_saddles_one_live_adult_and_cannot_replace_a_riders_seat() {
    let mut world = World::new(7);
    let mut life = Life::default();
    let saddle = Stack::one(329);
    life.entity(P, Body::Young(Pig), 10);
    life.entity(P, Body::Creature(Pig), 0);
    life.entity([1.5, 116., 0.5], Body::Creature(Pig), 10);
    life.entity(P, Body::Creature(Wolf), 8);
    let wolf = life.next_id;
    life.environment.owner.insert(wolf, 8);
    assert!(!life.dispense_resident(&world, AT, saddle));
    assert!(!life.dispense_resident(&world, AT, Stack::one(703)));
    assert!(life.alchemy.wolf_armor.is_empty());
    assert!(life.saddles.is_empty());
    life.entity(P, Body::Creature(Pig), 10);
    let pig = life.next_id;
    assert!(life.dispense_resident(&world, AT, saddle));
    assert_eq!(life.saddles.get(&pig), Some(&None));
    life.saddles.insert(pig, Some((8, 0)));
    let mut life = reload(&life);
    assert!(!life.dispense_resident(&world, AT, saddle));
    assert_eq!(life.environment.owner[&wolf], 8);
    assert_eq!(life.saddles[&pig], Some((8, 0)));
    let victim = life.entities.pop().unwrap();
    life.finish_creature(&mut world, victim, 0);
    assert_eq!(drops(&life, saddle), 1);
}

#[test]
fn dispensed_chests_keep_the_tamer_pack_capacity_and_contents() {
    let mut world = World::new(7);
    let chest = Stack::one(54);
    for kind in [Donkey, Mule, Llama, TraderLlama] {
        let mut life = Life::default();
        life.entity(P, Body::Creature(kind), kind.max_hp());
        let id = life.next_id;
        life.horses.insert(id, horses::Horse::stock(kind, id));
        assert!(!life.dispense_resident(&world, AT, chest));
        let h = life.horses.get_mut(&id).unwrap();
        assert!(h.strength.is_none() && h.cargo.is_empty());
        h.tamer = Some(71);
        if kind == Llama {
            h.strength = Some(2);
        }
        assert!(!life.dispense_resident(&world, AT, Stack { count: 2, ..chest }));
        assert!(life.dispense_resident(&world, AT, chest));
        let item = Stack::one(264);
        life.horses.get_mut(&id).unwrap().cargo[0] = Some(item);
        let mut life = reload(&life);
        assert!(!life.dispense_resident(&world, AT, chest));
        assert!(life.valid_horses());
        let h = &life.horses[&id];
        assert_eq!(h.tamer, Some(71));
        let expected = match kind {
            Llama => 6,
            TraderLlama => 3 * usize::from(h.strength.unwrap()),
            _ => 15,
        };
        assert_eq!(h.cargo.len(), expected);
        let victim = life.entities.remove(0);
        life.finish_creature(&mut world, victim, 0);
        assert_eq!((drops(&life, chest), drops(&life, item)), (1, 1));
    }
}

#[test]
fn an_adult_happy_ghast_keeps_the_exact_harness_and_refuses_a_second() {
    let world = World::new(7);
    let mut life = Life::default();
    life.entity(P, Body::Young(HappyGhast), HappyGhast.max_hp());
    let id = life.next_id;
    let harness = Stack {
        meta: 15,
        ..Stack::one(708)
    };
    assert!(!life.dispense_resident(&world, AT, harness));
    assert!(life.horses.is_empty());
    life.entities[0].body = Body::Creature(HappyGhast);
    assert!(life.dispense_resident(&world, AT, harness));
    let mut life = reload(&life);
    assert!(!life.dispense_resident(&world, AT, Stack::one(708)));
    assert_eq!(life.horses[&id].tack.armor, Some(harness));
    assert!(life.valid_horses());
}
