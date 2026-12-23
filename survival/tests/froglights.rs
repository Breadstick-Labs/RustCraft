use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative, item,
    life::{Aim, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{
    Block::{self, *},
    World, lighting,
    machines::Instrument,
    maps::Atlas,
    shape,
};

#[test]
fn froglight_and_dark_stone_stacks_have_distinct_keys_and_no_pose_metadata() {
    for (id, block, key) in [
        (4223, Some(CryingObsidian), "crying_obsidian"),
        (4224, Some(OchreFroglight), "ochre_froglight"),
        (4225, Some(PearlescentFroglight), "pearlescent_froglight"),
        (4226, Some(ReinforcedDeepslate), "reinforced_deepslate"),
        (4227, Some(TintedGlass), "tinted_glass"),
        (4228, Some(VerdantFroglight), "verdant_froglight"),
        (655, None, "amethyst_shard"),
    ] {
        let def = item(id).unwrap();
        assert_eq!(def.block_key, block.map(|_| key));
        assert_eq!(def.item_key, Some(key));
        let stack = Stack {
            id,
            count: 64,
            meta: 0,
        };
        assert_eq!(placement::block(stack), block);
        let mut slots =
            creative::search(key).filter(|(i, _, _)| creative::key(*i as usize) == Some(key));
        let (slot, found, _) = slots.next().unwrap();
        assert_eq!(found, stack);
        assert!(slots.next().is_none());
        assert_eq!(ItemSet::Current.palette(slot as usize), Some(stack));
        assert_eq!(ItemSet::Chest.palette(slot as usize), None);
        let data = serde_json::to_value(stack).unwrap();
        assert_eq!(data["meta"]["material"], 0);
        assert_eq!(serde_json::from_value::<Stack>(data).unwrap(), stack);
        for meta in [1, u64::MAX] {
            let bad = Stack { meta, ..stack };
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
    }
}

#[test]
fn tinted_glass_requires_four_shards_around_plain_glass_and_cannot_make_panes() {
    let mut grid = CraftGrid::default();
    for i in [1, 3, 5, 7] {
        grid.slots[i] = Some(Stack::one(655));
    }
    grid.slots[4] = Some(Stack::one(253));
    assert_eq!(grid.result(true), None);
    grid.slots[4] = Some(Stack::one(20));
    grid.slots.swap(0, 1);
    assert_eq!(grid.result(true), None);
    grid.slots.swap(0, 1);
    assert_eq!(grid.result(false), None);
    let mut inventory = Inventory::default();
    let output = Some(Stack {
        count: 2,
        ..Stack::one(4227)
    });
    assert_eq!(grid.collect(true, &mut inventory), output);
    assert_eq!(grid.slots, [None; 9]);
    assert_eq!(inventory.belt[0], output);
    grid.slots[..6].fill(Some(Stack::one(4227)));
    assert_eq!(grid.result(true), None);
}

#[test]
fn froglights_follow_each_clicked_face_and_keep_their_axes_across_reload() {
    let mut world = World::new(237);
    let mut life = Life::default();
    let mut player = Explorer::default();
    let mut atlas = Atlas::default();
    let mut map = 0;
    let mut placed = Vec::new();
    for (block, light, ink, sound) in [
        (CryingObsidian, 10, 143, Instrument::Drum),
        (OchreFroglight, 15, 191, Instrument::Harp),
        (PearlescentFroglight, 15, 221, Instrument::Harp),
        (ReinforcedDeepslate, 0, 224, Instrument::Drum),
        (TintedGlass, 0, 176, Instrument::Hat),
        (VerdantFroglight, 15, 230, Instrument::Harp),
    ] {
        let stack = Stack::one(block.launch_id());
        for axis in 0..3 {
            for sign in [-1, 1] {
                if light != 15 && (axis != 1 || sign != -1) {
                    continue;
                }
                let x = 3 * placed.len() as i32;
                let at = [x, 116, 0];
                let mut hit = at;
                hit[axis] += sign;
                world.set(hit[0], hit[1], hit[2], Stone);
                world.set(x, 116, 0, Air);
                let aim = Aim {
                    feet: [x as f32 + 0.5, 116., 3.5],
                    direction: [0., 0., -1.],
                    slot: 0,
                    hit: Some((hit, at)),
                    can_place: true,
                };
                player.pack.items.belt[0] = Some(stack);
                assert_eq!(
                    life.act(&mut world, &mut player, aim, false, Some(Command::Use))
                        .changed,
                    Some(at)
                );
                assert!(player.pack.items.belt[0].is_none());
                let pose = world.get(x, 116, 0);
                if light == 15 {
                    assert_eq!(pose.stone_pillar(), Some((block, axis)));
                } else {
                    assert_eq!(pose, block);
                }
                assert_eq!(placement::pick(pose), Some(stack));
                assert_eq!(pose.emission(), light);
                assert_eq!(lighting::opacity(pose), 15);
                assert_eq!(Instrument::above(pose), sound);
                assert!(shape::at(pose, [Air; 4], true).full());
                world.set(hit[0], hit[1], hit[2], Air);
                placed.push((x, pose));
            }
        }
        // Survey the uppermost cell so no generated terrain can cover it.
        world.set(4, world.max_y() - 1, 4, block);
        let pixels = atlas.survey(&world, &mut map, [4, 4]);
        assert_eq!(pixels[pixels.len() / 2], ink);
    }
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    for (x, pose) in placed {
        assert_eq!(loaded.get(x, 116, 0), pose);
        assert_eq!(Block::from_state_id(pose.state_id()), Some(pose));
    }
}
