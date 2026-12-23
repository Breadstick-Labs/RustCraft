//! Water changes blast exposure without changing the underlying masonry.
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, World};

#[test]
fn draining_and_refilling_every_volcanic_profile_changes_blast_exposure() {
    let mut world = World::new(15);
    let site = [16, 116, 0];
    let aim = Aim {
        feet: [16.5, 115., 2.5],
        hit: Some((site, [16, 116, 1])),
        direction: [0., 0., -1.],
        can_place: true,
        slot: 0,
    };
    let mut tested = 0;
    for &wet in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4122..=4147) && b.is_waterlogged())
    {
        let dry = wet.with_waterlogged(false);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(325));
        world.set(16, 116, 0, wet);
        for (expected, returned) in [(dry, 326), (wet, 325), (dry, 326)] {
            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(world.get(16, 116, 0), expected, "{wet:?}");
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(returned)));
            if expected == wet {
                let blast = life.machines.detonate(&mut world, site, 4, life.time);
                assert_eq!(blast.broken.get(&site), None, "{wet:?}");
                assert_eq!(world.get(16, 116, 0), wet);
            }
        }
        let blast = life.machines.detonate(&mut world, site, 4, life.time);
        assert_eq!(blast.broken.get(&site), Some(&dry), "{dry:?}");
        assert_eq!(world.get(16, 116, 0), Block::Air);
        tested += 1;
    }
    assert_eq!(tested, 6 * (2 + 8 + 1));
}
