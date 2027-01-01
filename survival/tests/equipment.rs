use rustcraft_survival::{
    Slot, Stack,
    alchemy::{Effect, mix},
    life::{Aim, Command, Explorer, Life, Station},
};
use rustcraft_voxel::{Block, World};
fn aim(p: [i32; 3]) -> Aim {
    Aim {
        feet: [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 1.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((p, [p[0], p[1] + 1, p[2]])),
        can_place: true,
    }
}
#[test]
fn stations_spend_levels_and_preserve_bottles_and_armor() {
    let mut world = World::new(7);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let p = [-16, 106, 15];
    let cmd = |life: &mut Life, w: &mut World, actor: &mut Explorer, c| {
        life.act(w, actor, aim(p), false, Some(c));
    };
    world.set(p[0], p[1], p[2], Block::EnchantingTable);
    actor.pack.items.belt[0] = Some(Stack::one(278));
    actor.pack.items.bag[0] = Some(Stack {
        count: 2,
        ..Stack::one(775)
    });
    actor.gear.gain(2000);
    cmd(&mut life, &mut world, &mut actor, Command::Use);
    cmd(
        &mut life,
        &mut world,
        &mut actor,
        Command::Click(Slot::Belt(0), false),
    );
    let before = actor.gear.levels;
    let cost = actor.gear.offers[1];
    cmd(&mut life, &mut world, &mut actor, Command::Enchant(1));
    assert_eq!(actor.gear.levels, before - u32::from(cost));
    assert_ne!(actor.pack.cursor.unwrap().spells().0, 0);
    cmd(&mut life, &mut world, &mut actor, Command::Enchant(1));
    assert_eq!(actor.gear.levels, before - u32::from(cost));
    cmd(&mut life, &mut world, &mut actor, Command::Close);
    world.set(p[0], p[1], p[2], Block::BrewingStand);
    actor.pack.items.belt[0] = Some(Stack::one(373));
    actor.pack.items.belt[1] = Some(Stack::one(372));
    actor.pack.items.belt[2] = Some(Stack::one(377));
    cmd(&mut life, &mut world, &mut actor, Command::Use);
    for (from, to) in [(0, 0), (1, 3), (2, 4)] {
        cmd(
            &mut life,
            &mut world,
            &mut actor,
            Command::Click(Slot::Belt(from), false),
        );
        cmd(
            &mut life,
            &mut world,
            &mut actor,
            Command::Click(Slot::Brew(to), false),
        );
    }
    for _ in 0..401 {
        life.tick(&mut world, &[]);
    }
    assert_eq!(
        life.brewing[0].1.bottles[0].unwrap().meta,
        u64::from(mix(0, 372).unwrap())
    );
    cmd(&mut life, &mut world, &mut actor, Command::Close);
    actor.pack.items.belt[0] = Some(Stack {
        id: 373,
        count: 1,
        meta: u64::from(mix(mix(0, 372).unwrap(), 378).unwrap()),
    });
    world.set(p[0], p[1], p[2], Block::Stone);
    cmd(&mut life, &mut world, &mut actor, Command::Use);
    for _ in 0..32 {
        assert_eq!(actor.gear.active(Effect::FireResistance), None);
        assert_eq!(actor.pack.items.belt[0].unwrap().id, 373);
        life.time += 1;
        life.act(&mut world, &mut actor, aim(p), false, None);
    }
    assert_eq!(actor.pack.items.belt[0].unwrap().id, 374);
    assert_eq!(actor.gear.active(Effect::FireResistance), Some(0));
    actor.station = Station::Pack;
    actor.pack.cursor = Some(Stack::one(310));
    cmd(
        &mut life,
        &mut world,
        &mut actor,
        Command::Click(Slot::Armor(1), false),
    );
    assert!(actor.pack.cursor.is_some());
    cmd(
        &mut life,
        &mut world,
        &mut actor,
        Command::Click(Slot::Armor(0), false),
    );
    assert_eq!(actor.gear.armor[0].unwrap().id, 310);
}

#[test]
fn thrown_potion_survives_a_checkpoint_and_applies_to_nearby_players() {
    let mut w = World::new(8);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let mut b = Explorer::default();
    let p = [-17, 104, 8];
    let mut target = aim(p);
    target.hit = None;
    target.direction = [0., -1., 0.];
    w.set(-17, 103, 9, Block::Stone);
    let awkward = mix(0, 372).unwrap();
    let resistance = mix(awkward, 378).unwrap();
    let splash = mix(resistance, 289).unwrap();
    a.pack.items.belt[0] = Some(Stack {
        id: 373,
        meta: u64::from(splash),
        count: 1,
    });
    l.act(&mut w, &mut a, target, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    let bytes = serde_json::to_vec(&l).unwrap();
    l = serde_json::from_slice(&bytes).unwrap();
    let one = target.feet;
    let two = [one[0] + 1., one[1], one[2]];
    for _ in 0..12 {
        l.tick(&mut w, &[one, two]);
        l.tick_actor(&mut w, &mut a, one, false);
        l.tick_actor(&mut w, &mut b, two, false);
    }
    assert_eq!(a.gear.active(Effect::FireResistance), Some(0));
    assert_eq!(b.gear.active(Effect::FireResistance), Some(0));
}
