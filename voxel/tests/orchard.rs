use rustcraft_voxel::{Block, Generator, World, lighting, shape};
use tempfile::tempdir;

#[test]
fn orchard_poses_reload_across_a_chunk_edge_below_zero() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("orchard");
    let mut world = World::with_generator(76, Generator::Tall);
    let mut states = vec![Block::Carrots7, Block::Wildflowers4West];
    for age in 0..4 {
        let bush = Block::sweet_berry_bush(age);
        assert_eq!(bush.sweet_berry_age(), Some(age));
        assert_eq!(bush.launch_id(), 4253);
        assert_eq!(bush.ticks_as_plant(), age < 3);
        states.push(bush);
    }
    for age in 0..3 {
        for (turn, offset) in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]]
            .into_iter()
            .enumerate()
        {
            let pod = Block::cocoa(turn as u8, age);
            assert_eq!(pod.launch_id(), 4254);
            assert_eq!(pod.cocoa_age(), Some(age));
            assert_eq!(pod.plant_turn(), Some(turn as u8));
            assert_eq!(pod.support(), Some(offset));
            assert_eq!(pod.attached([0, -1, 0]), None);
            assert_eq!(Block::cocoa(0, age).attached(offset), Some(pod));
            let bounds = shape::at(pod, [Block::Air; 4], true).bounds().unwrap();
            assert_eq!(bounds.min[1], 7 - 2 * age);
            assert_eq!(bounds.max[1], 12);
            assert_eq!(
                [
                    bounds.min[2],
                    16 - bounds.max[0],
                    16 - bounds.max[2],
                    bounds.min[0]
                ][turn],
                1
            );
            assert_eq!(pod.ticks_as_plant(), age < 2);
            states.push(pod);
        }
    }
    for age in 0..8 {
        let crop = Block::potatoes(age);
        assert_eq!(crop.launch_id(), 4255);
        assert_eq!(crop.potato_age(), Some(age));
        assert_eq!(crop.crop_age(), Some(age));
        assert_eq!(crop.ticks_as_plant(), age < 7);
        states.push(crop);
    }
    for (x, b) in states.iter().copied().enumerate() {
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert_eq!(lighting::opacity(b), 0);
        assert_eq!(b.is_solid(), b.cocoa_age().is_some());
        assert_eq!(
            shape::at(b, [Block::Air; 4], true).bounds().is_some(),
            b.is_solid()
        );
        world.set(x as i32, -21, -1, b);
    }
    world.save(&path).unwrap();
    let mut restored = World::load(&path).unwrap();
    for (x, b) in states.into_iter().enumerate() {
        assert_eq!(restored.get(x as i32, -21, -1), b);
    }
}
