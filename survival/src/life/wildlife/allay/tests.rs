use super::*;
use Command::{Attack, RepeatUse, Use};
use Creature::Allay;

const HOME: Point = [0.5, 100., 0.5];
const NEST: Point = [0.5, 101., -1.5];

fn pen() -> (Life, World, u64) {
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut w = World::new(39);
    for x in -4..14 {
        for z in -4..2 {
            w.set(x, 99, z, Block::Stone);
            for y in 100..106 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    l.spawn_creature(NEST, Allay);
    let id = l.entities[0].id;
    (l, w, id)
}

fn actor(owner: u64, item: Option<Stack>) -> Explorer {
    let mut a = Explorer {
        owner,
        ..Default::default()
    };
    a.pack.items.belt[0] = item;
    a
}

fn press(l: &mut Life, w: &mut World, a: &mut Explorer, cmd: Command) {
    let aim = Aim {
        feet: HOME,
        direction: [0., -0.1, -0.995],
        slot: 0,
        hit: None,
        can_place: false,
    };
    l.act(w, a, aim, false, Some(cmd));
}

fn save(l: &Life) -> Life {
    let saved: Life = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(saved.valid_allays());
    saved
}

#[test]
fn sample_is_one_and_only_the_display_item_is_public() {
    let (mut l, mut w, id) = pen();
    let wool = Stack {
        id: 35,
        meta: 6,
        count: 3,
    };
    let mut a = actor(11111111, Some(wool));
    press(&mut l, &mut w, &mut a, RepeatUse);
    assert!(l.allay_sample(id).is_none());
    press(&mut l, &mut w, &mut a, Use);
    let sample = Stack { count: 1, ..wool };
    assert_eq!(l.allay_sample(id), Some(sample));
    assert_eq!(a.pack.items.belt[0], Some(Stack { count: 2, ..wool }));
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(a.pack.items.belt[0].unwrap().count, 2);
    l.families.allays.get_mut(&id).unwrap().cargo = Some(wool);
    l = save(&l);
    let entities = l.visible(HOME);
    assert_eq!(entities[0].fleece, 11);
    assert_eq!(l.entities[0].fleece, 0);
    let mut view = l.village_view(HOME, 99, &entities);
    assert!(view.valid());
    assert!(!serde_json::to_string(&view).unwrap().contains("11111111"));
    assert_eq!(view.allay_item(id), Some(sample));
    assert_eq!(l.village_view(HOME, 99, &[]).allay_item(id), None);
    view.allay_items.push((id, sample));
    assert!(!view.valid());
    view.allay_items = vec![(id, wool)];
    assert!(!view.valid());
    let mut b = actor(7, None);
    press(&mut l, &mut w, &mut b, Use);
    assert_eq!(b.pack.items.belt[0], Some(sample));
    assert!(!l.families.liked_by(id, a.owner));
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [wool]);
    assert_eq!(save(&l).visible(HOME)[0].fleece, 8);
}

#[test]
fn owner_cannot_hit_but_another_player_can_and_death_returns_both_slots_once() {
    let (mut l, mut w, id) = pen();
    let tool = Stack {
        id: 257,
        meta: 29,
        count: 1,
    };
    let mut a = actor(0, Some(tool));
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(a.pack.items.belt[0], None);
    l.families.assign_solo_owner(7);
    a.owner = 7;
    l = save(&l);
    press(&mut l, &mut w, &mut a, Attack);
    assert_eq!(l.entities[0].health, 20);
    assert!(!l.creature_recovery.contains_key(&id));
    let spare = Stack {
        id: 257,
        meta: 73,
        count: 1,
    };
    l.families.allays.get_mut(&id).unwrap().cargo = Some(spare);
    l.entities[0].health = 1;
    let mut b = actor(8, None);
    press(&mut l, &mut w, &mut b, Attack);
    assert!(l.families.allays.is_empty());
    assert_eq!(l.encounter.consume_creature_reward(id), None);
    assert_eq!(
        save(&l).physical_stacks().collect::<Vec<_>>(),
        [tool, spare]
    );
    assert_eq!(
        l.village_view(HOME, 7, &l.visible(HOME)).allay_item(id),
        None
    );
}

#[test]
fn missing_legacy_state_is_safe_and_orphan_cargo_is_invalid() {
    let (mut l, mut w, id) = pen();
    assert!(!serde_json::to_string(&l).unwrap().contains("allays"));
    l = save(&l);
    let mut a = actor(99, Some(Stack::one(1)));
    a.mode = Mode::Creative;
    press(&mut l, &mut w, &mut a, Use);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(1)));
    assert_eq!(l.allay_sample(id), Some(Stack::one(1)));
    let mut invalid = save(&l);
    invalid.families.allays.get_mut(&id).unwrap().cargo = Some(Stack::one(4));
    assert!(!invalid.valid_allays());
    invalid.entities.clear();
    assert!(!invalid.valid_allays());
    l.entities[0].body = Body::Creature(Creature::Parrot);
    assert!(!l.valid_allays());
}
