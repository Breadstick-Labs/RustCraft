use rustcraft_survival::{
    Slot, Stack,
    life::{Aim, Body, Command, Creature, Explorer, Life},
};
use rustcraft_voxel::{Block, Generator, World};

type Point = [f32; 3];

fn aim(feet: Point) -> Aim {
    Aim {
        feet,
        direction: [1., 0., 0.],
        slot: 0,
        hit: None,
        can_place: true,
    }
}

fn belt(actor: &Explorer, id: u16) -> Option<u8> {
    actor
        .pack
        .items
        .belt
        .iter()
        .position(|s| s.is_some_and(|s| s.id == id))
        .map(|s| s as u8)
}

fn click(life: &mut Life, w: &mut World, a: &mut Explorer, at: Aim, c: Command) {
    life.act(w, a, at, false, Some(c));
}

fn ingredient(life: &mut Life, w: &mut World, a: &mut Explorer, at: Aim, id: u16, index: u8) {
    let source = Slot::Belt(belt(a, id).unwrap());
    click(life, w, a, at, Command::Click(source, false));
    click(life, w, a, at, Command::Click(Slot::Grid(index), true));
    if a.pack.cursor.is_some() {
        click(life, w, a, at, Command::Click(source, false));
    }
}

fn pickup(life: &mut Life, w: &mut World, a: &mut Explorer, id: u16) -> bool {
    let Some(pos) = life
        .entities
        .iter()
        .find_map(|e| matches!(e.body, Body::Drop(s) if s.id == id).then_some(e.at))
    else {
        return false;
    };
    for _ in 0..12 {
        life.tick(w, &[pos]);
        life.tick_actor(w, a, pos, false);
    }
    belt(a, id).is_some()
}

// Follow the selected creature between swings. Waypoints skip navigation and movement.
fn defeat(life: &mut Life, w: &mut World, a: &mut Explorer, id: u64) {
    for _ in 0..45 {
        let Some(e) = life.entities.iter().find(|e| e.id == id) else {
            return;
        };
        let pos = [e.at[0] - 1.6, e.at[1] - 0.97, e.at[2]];
        let mut attack = aim(pos);
        attack.slot = 8;
        click(life, w, a, attack, Command::Attack);
        for _ in 0..10 {
            life.tick(w, &[pos]);
        }
    }
    panic!("Selected creature survived the encounter");
}

fn hunt(
    life: &mut Life,
    w: &mut World,
    a: &mut Explorer,
    base: Point,
    species: Creature,
    item: u16,
) {
    let q = rustcraft_voxel::ChunkPos::at(base[0].floor() as i32, base[2].floor() as i32);
    for dx in -4..=4 {
        for dz in -4..=4 {
            w.column(rustcraft_voxel::ChunkPos {
                x: q.x + dx,
                z: q.z + dz,
            });
        }
    }
    for _ in 0..12_000 {
        life.tick(w, &[base]);
        if let Some(id) = life
            .entities
            .iter()
            .find_map(|e| matches!(e.body,Body::Creature(k) if k == species).then_some(e.id))
        {
            defeat(life, w, a, id);
            if pickup(life, w, a, item) {
                return;
            }
        }
    }
    panic!("Failed to obtain item {item} from a naturally spawned {species:?}");
}

#[test]
fn generated_fortress_and_overworld_mobs_supply_a_crafted_locator_eye() {
    let seed = 64;
    let mut home = World::new(seed);
    let mut nether = World::with_generator(seed, Generator::Nether);
    let mut overworld_life = Life::default();
    let mut nether_life = Life::default();
    let mut player = Explorer::default();
    player.pack.items.belt[8] = Some(Stack::one(267));
    let [x, y, z] = Generator::Nether.spawn(seed);
    assert_eq!(nether.get(x, y - 1, z), Block::NetherBricks);
    hunt(
        &mut nether_life,
        &mut nether,
        &mut player,
        [x as f32 + 0.5, y as f32, z as f32 + 0.5],
        Creature::Blaze,
        369,
    );

    let spawn = Generator::Launch.spawn(seed).map(|v| v as f32);
    overworld_life.set_world_time(14_000);
    hunt(
        &mut overworld_life,
        &mut home,
        &mut player,
        spawn,
        Creature::Enderman,
        368,
    );
    let at = aim(spawn);
    click(
        &mut overworld_life,
        &mut home,
        &mut player,
        at,
        Command::Inventory,
    );
    ingredient(&mut overworld_life, &mut home, &mut player, at, 369, 0);
    click(
        &mut overworld_life,
        &mut home,
        &mut player,
        at,
        Command::Click(Slot::CraftResult, false),
    );
    ingredient(&mut overworld_life, &mut home, &mut player, at, 368, 0);
    ingredient(&mut overworld_life, &mut home, &mut player, at, 377, 1);
    click(
        &mut overworld_life,
        &mut home,
        &mut player,
        at,
        Command::Click(Slot::CraftResult, false),
    );
    click(
        &mut overworld_life,
        &mut home,
        &mut player,
        at,
        Command::Close,
    );
    let mut throw = at;
    throw.slot = usize::from(belt(&player, 381).unwrap());
    click(
        &mut overworld_life,
        &mut home,
        &mut player,
        throw,
        Command::Use,
    );
    for _ in 0..65 {
        overworld_life.tick(&mut home, &[spawn]);
    }
    let view = overworld_life.encounter.view(spawn);
    let observed = view
        .eyes
        .first()
        .expect("A crafted eye must produce a locator");
    let nearest = home
        .generator()
        .strongholds(seed)
        .min_by_key(|p| i64::from(p[0]).pow(2) + i64::from(p[1]).pow(2))
        .unwrap();
    let distance = (nearest[0] as f32).hypot(nearest[1] as f32);
    assert!((observed[0] - 12. * nearest[0] as f32 / distance).abs() < 0.1);
    assert!((observed[2] - 12. * nearest[1] as f32 / distance).abs() < 0.1);
}

#[test]
fn mined_gravel_lights_the_gate_and_feathers_make_arrows_at_the_table() {
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut a = Explorer::default();
    // Isolate the supply routes with a supported gravel course and prepared workstations.
    for x in 0..120 {
        w.set(x, 99, 0, Block::Stone);
        w.set(x, 100, 0, Block::Gravel);
    }
    for x in 0..120 {
        let p = [x, 100, 0];
        let mut hit = aim([x as f32 + 0.5, 100., 1.5]);
        hit.hit = Some((p, [x, 100, 1]));
        for _ in 0..30 {
            if w.get(x, 100, 0) != Block::Gravel {
                break;
            }
            life.act(&mut w, &mut a, hit, true, None);
        }
        assert_eq!(w.get(x, 100, 0), Block::Air);
        pickup(&mut life, &mut w, &mut a, 318);
        if belt(&a, 318).is_some_and(|i| a.pack.items.belt[i as usize].unwrap().count >= 2) {
            break;
        }
    }
    let at = aim([0.5, 100., 1.5]);
    a.pack.items.belt[8] = Some(Stack::one(265));
    click(&mut life, &mut w, &mut a, at, Command::Inventory);
    ingredient(&mut life, &mut w, &mut a, at, 265, 0);
    ingredient(&mut life, &mut w, &mut a, at, 318, 4);
    click(
        &mut life,
        &mut w,
        &mut a,
        at,
        Command::Click(Slot::CraftResult, false),
    );
    click(&mut life, &mut w, &mut a, at, Command::Close);
    for x in -1..=2 {
        for dy in -1..=3 {
            let border = x == -1 || x == 2 || dy == -1 || dy == 3;
            w.set(
                x,
                100 + dy,
                0,
                if border { Block::Obsidian } else { Block::Air },
            );
        }
    }
    let mut fire = at;
    fire.slot = usize::from(belt(&a, 259).unwrap());
    fire.hit = Some(([0, 99, 0], [0, 100, 0]));
    click(&mut life, &mut w, &mut a, fire, Command::Use);
    assert_eq!(w.get(0, 100, 0), Block::NetherPortal);
    let entry = (0..80)
        .find_map(|_| a.journey.contact(&mut w, [0.5, 100., 0.5]))
        .unwrap();
    assert_eq!(entry.dest, rustcraft_survival::travel::Dimension::Nether);
    a.pack.items.belt[8] = Some(Stack::one(267));
    for _ in 0..24 {
        life.entity([5.5, 100., 5.5], Body::Creature(Creature::Chicken), 4);
        let id = life.entities.last().unwrap().id;
        defeat(&mut life, &mut w, &mut a, id);
        if pickup(&mut life, &mut w, &mut a, 288) {
            break;
        }
    }
    a.pack.items.belt[8] = Some(Stack::one(280));
    w.set(0, 100, 1, Block::CraftingTable);
    let mut table = at;
    table.hit = Some(([0, 100, 1], [0, 101, 1]));
    click(&mut life, &mut w, &mut a, table, Command::Use);
    for (id, at_grid) in [(318, 0), (280, 3), (288, 6)] {
        ingredient(&mut life, &mut w, &mut a, table, id, at_grid);
    }
    click(
        &mut life,
        &mut w,
        &mut a,
        table,
        Command::Click(Slot::CraftResult, false),
    );
    let arrows = a.pack.items.belt[usize::from(belt(&a, 262).unwrap())].unwrap();
    assert_eq!(arrows.count, 4);
}

#[test]
fn player_arrows_can_recover_bones_and_ammunition_from_skeletons() {
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let origin = [0.5, 115., 0.5];
    let shot = aim(origin);
    actor.pack.items.belt[0] = Some(Stack::one(261));
    actor.pack.items.belt[1] = Some(Stack {
        count: 16,
        ..Stack::one(262)
    });
    for _ in 0..16 {
        click(&mut life, &mut w, &mut actor, shot, Command::Use);
        for _ in 0..20 {
            life.tick(&mut w, &[origin]);
        }
        life.entity([3., 116., 0.5], Body::Creature(Creature::Skeleton), 1);
        click(&mut life, &mut w, &mut actor, shot, Command::ReleaseWeapon);
        for _ in 0..3 {
            life.tick(&mut w, &[origin]);
        }
        let drops = |id| {
            life.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s.id == id))
        };
        if drops(262) && drops(352) {
            return;
        }
    }
    panic!("Skeleton kills failed to produce their ordinary arrow and bone drops");
}
