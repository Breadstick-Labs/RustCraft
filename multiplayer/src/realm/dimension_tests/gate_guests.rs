//! Nether mobs can cross a ready pair while the players stay put.
use super::*;
use crate::SlotState;
use Dimension::{Nether, Overworld};
use rustcraft_survival::life::{
    Body,
    Creature::{Piglin, Pigman},
    Explorer, Life,
};
use rustcraft_voxel::{World, player::Player};
use std::collections::BTreeMap;

fn setup(life: &mut Life, world: &mut World) {
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.gates.push(portals::build_gate(world, [8, 99, 8]));
    world.set(8, 98, 12, Block::Stone);
    world.set(8, 99, 12, Block::Air);
    world.set(8, 100, 12, Block::Air);
}

#[test]
fn independent_arrivals_in_both_directions_reach_the_other_client_and_save() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Standing watch", None)?;
    let sides = [
        ([1; 32], Overworld, Pigman, Piglin),
        ([2; 32], Nether, Piglin, Pigman),
    ];
    for (id, dim, outgoing, _) in sides {
        realm.join(id, format!("Watcher{}", id[0]), 2)?;
        realm.explorers.get_mut(&id).unwrap().journey.dimension = dim;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([8.5, 99., 12.5]);
        let layer = realm.layers.get_mut(&dim).unwrap();
        setup(&mut layer.life, &mut layer.world);
        layer.life.entity([8.5, 99., 8.5], Body::Young(outgoing), 7);
    }
    realm.step();
    for (id, dim, _, incoming) in sides {
        assert_eq!(realm.explorers[&id].journey.dimension, dim);
        let residents = &realm.layers[&dim].life.entities;
        assert_eq!(residents.len(), 1);
        assert!(matches!(residents[0].body,Body::Young(kind) if kind == incoming));
        assert_eq!(residents[0].health, 7);
    }
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "", None)?;
    for (id, dim, _, incoming) in sides {
        let (player, mut cursor) = realm.join(id, format!("Watcher{}", id[0]), 2)?;
        assert_eq!(player.dimension, dim);
        let frame = realm.frame(&id, &mut cursor)?;
        assert_eq!(frame.entities.len(), 1);
        assert!(matches!(frame.entities[0].body,Body::Young(kind) if kind == incoming));
        realm.layers.get_mut(&dim).unwrap().life.entities[0].at = [8.5, 99., 8.5];
    }
    realm.step();
    for (_, dim, _, incoming) in sides {
        let residents = &realm.layers[&dim].life.entities;
        assert_eq!(residents.len(), 1);
        assert!(matches!(residents[0].body,Body::Young(kind) if kind == incoming));
    }
    Ok(())
}

#[test]
fn embedded_guest_waits_for_an_already_loaded_gate_in_a_parked_layer() -> Result<()> {
    let mut slot = SlotState {
        player: &mut Player::new(71),
        explorer: &mut Explorer::default(),
        world: &mut World::with_generator(71, Generator::CURRENT),
        life: &mut Life::default(),
        parked: &mut BTreeMap::new(),
        other_life: &mut BTreeMap::new(),
    };
    setup(slot.life, slot.world);
    slot.player.relocate([8.5, 99., 12.5]);
    let mut nether = World::with_generator(71, Nether.generator_for(Generator::CURRENT));
    let mut dest = Life::default();
    setup(&mut dest, &mut nether);
    nether.unload(rustcraft_voxel::ChunkPos::at(8, 8));
    slot.parked.insert(Nether, nether);
    slot.other_life.insert(Nether, dest);
    slot.life.entity([8.5, 99., 8.5], Body::Creature(Pigman), 8);
    let mut driver = slot.open()?;
    let count = slot.parked[&Nether].loaded_count();
    slot.advance(&mut driver);
    assert_eq!(slot.parked[&Nether].loaded_count(), count);
    assert!(slot.other_life[&Nether].entities.is_empty());
    assert_eq!(slot.life.entities.len(), 1);
    assert_eq!(
        slot.parked.get_mut(&Nether).unwrap().get(8, 99, 8),
        Block::NetherPortal
    );
    slot.advance(&mut driver);
    assert!(slot.life.entities.is_empty());
    assert_eq!(slot.other_life[&Nether].entities.len(), 1);
    assert_eq!(slot.explorer.journey.dimension, Overworld);
    Ok(())
}
