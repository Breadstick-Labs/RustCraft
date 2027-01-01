use super::*;
use Creature::Chicken;

fn egg(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(344)
    }
}

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

#[test]
fn egg_stacks_keep_distinct_names_slots_and_legacy_data() {
    let mut pack = Explorer::default().pack.items;
    for (meta, slot, key, name) in [
        (0, 201, "egg", "Egg"),
        (1, 1676, "blue_egg", "Blue Egg"),
        (2, 1677, "brown_egg", "Brown Egg"),
    ] {
        let s = egg(meta);
        assert_eq!(crate::creative::key(slot), Some(key));
        assert_eq!(crate::creative::stack(slot), Some(Stack { count: 16, ..s }));
        assert_eq!(crate::labels::name(Some(s)), name);
        assert_eq!(s.damage(), 0);
        assert!(s.valid() && s.valid_for_transfer());
        assert_eq!(pack.insert(s), None);
        assert_eq!(pack.belt[meta as usize], Some(s));
        let json = serde_json::to_value(s).unwrap();
        if meta == 0 {
            assert_eq!(json, serde_json::json!({"id":344,"meta":0,"count":1}));
        }
        assert_eq!(serde_json::from_value::<Stack>(json).unwrap(), s);
    }
    for (meta, count) in [(1, 0), (2, 17), (3, 1), (257, 1), (u64::MAX, 1)] {
        let s = Stack { count, ..egg(meta) };
        assert!(!s.valid() && !s.valid_for_transfer());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(s).unwrap()).is_err());
    }
}

#[test]
fn a_restored_egg_can_always_be_sent_to_observers() {
    let mut life = Life::default();
    life.throw_item(point(0, 0), [1., 0., 0.], 344, None);
    for color in [0, 1, 2, 3, 255] {
        life.entities[0].form = Form::Egg { color };
        let data = serde_json::to_vec(&life).unwrap();
        assert_eq!(serde_json::from_slice::<Life>(&data).is_ok(), color <= 2);
    }
    let mut old = serde_json::to_value(&life).unwrap();
    old["entities"][0].as_object_mut().unwrap().remove("form");
    assert_eq!(
        serde_json::from_value::<Life>(old).unwrap().entities[0]
            .form
            .egg_color(),
        0
    );
}

#[test]
fn first_egg_follows_the_hen_coat_without_voice_bits() {
    for (coat, meta) in [(0, 0), (1, 2), (2, 1)] {
        let (mut life, mut w) = arena();
        let (mut farmer, p) = player(42, 1);
        farmer.pack.items.belt[0] = Some(Stack::one(295));
        life.spawn_creature(point(0, 0), Chicken);
        life.entities[0].form = Form::breed(Creature::Chicken, coat, 1);
        let id = life.entities[0].id;
        life.tick_players(&mut w, [(&farmer, &p)]);
        let wait = life.brains[&id].egg_wait;
        assert!((6000..=12000).contains(&(wait + 1)));
        life = reload(&life);
        for _ in 1..wait {
            life.tick_players(&mut w, [(&farmer, &p)]);
        }
        assert_eq!(life.brains[&id].egg_wait, 1);
        life.tick_players(&mut w, [(&farmer, &p)]);
        let saved = reload(&life);
        let drops = saved
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(drops, [egg(meta)], "coat {coat}");
    }
}

fn throw_egg(meta: u64, id: u64, dispense: bool) -> Vec<u8> {
    let (mut life, mut w) = arena();
    life.next_id = id - 1;
    let (mut actor, p) = player(42, 0);
    let gaze = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    for y in Y..=Y + 2 {
        w.set(0, y, -5, Block::Stone);
    }
    if dispense {
        let station = [0, Y + 1, 0];
        let lever = [0, Y + 2, 0];
        for (pos, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
            w.set(pos[0], pos[1], pos[2], b);
            life.machines.edit(&mut w, pos, gaze.direction, [0, -1, 0]);
        }
        assert!(life.machines.load_dispenser(&mut w, station, 344, meta, 16));
        life = reload(&life);
        assert!(life.machines.interact(&mut w, lever, 0));
        ticks(&mut life, &mut w, point(0, 2), 5);
        assert!(life.machines.dispenser_stacks(station).next().is_none());
    } else {
        actor.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..egg(meta)
        });
        life.act(&mut w, &mut actor, gaze, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], Some(egg(meta)));
        life.tick(&mut w, &[p.feet]);
    }
    life = reload(&life);
    let view = life.visible(p.feet);
    assert_eq!(view.len(), 1);
    assert!(matches!(view[0].body, Body::Thrown { item: 344, .. }));
    assert_eq!(view[0].id, id);
    assert_eq!(view[0].form.egg_color(), meta as u8);
    assert_eq!(
        life.throwers.get(&id).copied(),
        (!dispense).then_some(actor.owner)
    );
    ticks(&mut life, &mut w, point(0, 2), 10);
    reload(&life)
        .entities
        .iter()
        .map(|e| {
            assert!(matches!(e.body, Body::Young(Chicken)));
            assert_eq!(e.health, Chicken.max_hp());
            e.form.coat()
        })
        .collect()
}

#[test]
fn hand_eggs_keep_their_coat_through_impact() {
    // Seed 7, impact on tick 7. The same draw must apply to every color.
    for (meta, coat) in [(0, 0), (1, 2), (2, 1)] {
        for (id, count) in [(1, 0), (5, 1), (99, 4)] {
            assert_eq!(throw_egg(meta, id, false), vec![coat; count]);
        }
    }
}

#[test]
fn dispensed_eggs_keep_their_coat_through_impact() {
    // A powered dispenser releases on tick 5 and hits on tick 10.
    for (meta, coat) in [(0, 0), (1, 2), (2, 1)] {
        for (id, count) in [(1, 0), (10, 1), (171, 4)] {
            assert_eq!(throw_egg(meta, id, true), vec![coat; count]);
        }
    }
}
