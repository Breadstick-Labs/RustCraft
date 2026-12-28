use super::*;
use rustcraft_voxel::machines::DeviceSound;

impl Basin {
    fn sounds(&mut self, sound: DeviceSound) -> Vec<(u64, [i32; 3])> {
        self.life.take_changes();
        self.life
            .machines
            .audible_devices(self.life.time, [0.5, 110., 0.5])
            .filter(|event| event.sound == sound)
            .map(|event| (event.tick, event.at))
            .collect()
    }

    fn cools_once(&mut self, site: [i32; 3]) {
        let expected = [(self.life.time, site)];
        assert_eq!(self.sounds(DeviceSound::CoolLava), expected);
        // Inspecting and collecting changes twice must not emit again.
        assert_eq!(self.sounds(DeviceSound::CoolLava), expected);
    }
}

#[test]
fn side_and_overhead_contact_are_immediate_in_both_orders_across_a_save() {
    for [x, y, z] in [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0]] {
        for (lava, product) in [
            (Lava, Obsidian),
            (LavaFlow4, Cobblestone),
            (FallingLava, Cobblestone),
        ] {
            let hot = [0, 110, 0];
            let wet = [x, 110 + y, z];
            for reverse in [false, true] {
                let mut b = Basin::new(Generator::Trials);
                let mut pours = [(hot, lava), (wet, Water)];
                if reverse {
                    pours.reverse();
                }
                b.edit(pours[0].0, pours[0].1);
                b.restart();
                b.edit(pours[1].0, pours[1].1);
                assert_eq!(b.world.loaded_block(hot), Some(product));
                assert_eq!(b.world.loaded_block(wet), Some(Water));
                b.cools_once(hot);
                b.restart();
                b.step(1);
                assert!(b.sounds(DeviceSound::CoolLava).is_empty());
                assert_eq!(b.world.loaded_block(hot), Some(product));
            }
        }
    }
}

#[test]
fn a_water_wave_cools_only_the_touched_cell_and_strands_the_tail() {
    for overhead in [false, true] {
        let mut b = Basin::new(Generator::Trials);
        b.channel(-2, 1);
        b.edit([-2, 110, 0], Lava);
        b.step(95);
        assert_eq!(b.world.get(0, 110, 0), LavaFlow4);
        assert_eq!(b.world.get(1, 110, 0), LavaFlow6);
        if overhead {
            // Prevent a second path over the plug to the protected inlet.
            for y in [111, 112] {
                for (x, z) in [(-1, 0), (1, 0), (0, 1), (0, -1)] {
                    b.world.set(x, y, z, Stone);
                }
            }
            b.edit([0, 112, 0], Water);
        } else {
            b.edit([0, 110, 2], Water);
            b.edit([0, 110, 1], Air);
        }
        b.step(4);
        assert_eq!(b.world.get(0, 110, 0), LavaFlow4);
        b.step(1);
        assert_eq!(b.world.get(0, 110, 0), Cobblestone);
        b.cools_once([0, 110, 0]);
        b.step(60);
        assert_eq!(b.world.get(-2, 110, 0), Lava);
        assert_eq!(b.world.get(1, 110, 0), Air);
    }
}

#[test]
fn a_waterfall_cools_a_source_only_when_the_front_reaches_its_top_face() {
    let mut b = Basin::new(Generator::Trials);
    for y in 110..=114 {
        for (x, z) in [(-1, 0), (1, 0), (0, 1), (0, -1)] {
            b.world.set(x, y, z, Stone);
        }
    }
    b.edit([0, 110, 0], Lava);
    b.edit([0, 114, 0], Water);
    b.step(14);
    assert_eq!(b.world.get(0, 110, 0), Lava);
    assert_eq!(b.world.get(0, 111, 0), Air);
    b.step(1);
    assert_eq!(b.world.get(0, 111, 0), FallingWater);
    assert_eq!(b.world.get(0, 110, 0), Obsidian);
    b.cools_once([0, 110, 0]);
}

#[test]
fn the_downward_lava_step_turns_the_water_to_stone_on_its_own_clock() {
    for (g, period) in [(Generator::Trials, 30), (Generator::TallNether, 10)] {
        for distance in [1, 5] {
            let mut b = Basin::new(g);
            b.channel(-2, 0);
            for y in 111..=110 + distance {
                for (x, z) in [(-2, 0), (0, 0), (-1, -1), (-1, 1)] {
                    b.world.set(x, y, z, Stone);
                }
            }
            if distance == 1 {
                b.edit([-1, 110, 0], Water);
            } else {
                b.edit([-2, 110, 0], Water);
                b.step(10);
                assert_eq!(b.world.get(-1, 110, 0), FlowingWater);
            }
            b.edit([-1, 110 + distance, 0], Lava);
            b.step(period * distance as u64 - 1);
            assert!(b.world.get(-1, 110, 0).is_water());
            b.restart();
            b.step(1);
            assert_eq!(b.world.get(-1, 110, 0), Stone);
            assert_eq!(
                b.world.get(-1, 111, 0),
                if distance == 1 { Lava } else { FallingLava }
            );
            assert_eq!(b.world.get(-1, 110 + distance, 0), Lava);
            assert_eq!(b.world.get(-1, 109, 0), Stone);
            b.cools_once([-1, 110, 0]);
        }
    }
}

#[test]
fn diagonal_sources_only_react_after_a_gap_opens() {
    let mut b = Basin::new(Generator::Trials);
    for x in -1..=2 {
        for z in -1..=2 {
            b.world.set(x, 110, z, Stone);
        }
    }
    b.edit([0, 110, 0], Water);
    b.edit([1, 110, 1], Lava);
    b.step(60);
    assert_eq!(b.world.get(1, 110, 1), Lava);
    assert!(b.sounds(DeviceSound::CoolLava).is_empty());
    b.edit([1, 110, 0], Air);
    b.step(4);
    assert_eq!(b.world.get(1, 110, 1), Lava);
    b.step(1);
    assert_eq!(b.world.get(1, 110, 0), FlowingWater);
    assert_eq!(b.world.get(1, 110, 1), Obsidian);
    b.cools_once([1, 110, 1]);
}

#[test]
fn five_space_generator_refills_ten_times_without_spending_either_feed() {
    let mut b = Basin::new(Generator::Trials);
    b.channel(-2, 2);
    b.world.set(-1, 109, 0, Air);
    b.world.set(-1, 108, 0, Stone);
    b.edit([-2, 110, 0], Water);
    b.step(20);
    b.edit([2, 110, 0], Lava);
    b.step(30);
    assert_eq!(b.world.get(1, 110, 0), LavaFlow2);
    let mut miner = Explorer::default();
    miner.pack.items.belt[0] = Some(Stack::one(285));
    let aim = Aim {
        feet: [0.5, 111., 1.5],
        direction: [0., -0.8944272, -0.4472136],
        slot: 0,
        hit: Some(([0, 110, 0], [0, 111, 0])),
        can_place: false,
    };
    for turn in 0..=10 {
        if turn != 0 {
            // Mine through the Survival action. Count the material formed
            // independently of where the resulting drop lands.
            for _ in 0..40 {
                b.step(1);
                let out = b.life.act(&mut b.world, &mut miner, aim, true, None);
                if out.changed == Some([0, 110, 0]) {
                    break;
                }
            }
            assert_eq!(b.world.get(0, 110, 0), Air, "mining cycle {turn}");
            b.life.act(&mut b.world, &mut miner, aim, false, None);
        }
        b.step(29);
        assert_eq!(b.world.get(0, 110, 0), Air, "early on cycle {turn}");
        if turn == 5 {
            b.restart();
        }
        b.step(1);
        assert_eq!(b.world.get(0, 110, 0), Cobblestone, "cycle {turn}");
        b.cools_once([0, 110, 0]);
        assert_eq!(b.world.get(-2, 110, 0), Water);
        assert_eq!(b.world.get(-1, 109, 0), FallingWater);
        assert_eq!(b.world.get(2, 110, 0), Lava);
    }
}

#[test]
fn basalt_needs_both_blue_ice_and_soul_soil_on_arrival() {
    for (support, side, expected) in [
        (SoulSoil, BlueIce, Basalt),
        (SoulSoil, Stone, LavaFlow2),
        (SoulSand, BlueIce, LavaFlow2),
    ] {
        let mut b = Basin::new(Generator::Trials);
        b.channel(-1, 0);
        b.world.set(0, 109, 0, support);
        b.world.set(0, 110, 1, side);
        b.edit([-1, 110, 0], Lava);
        b.step(29);
        assert_eq!(b.world.get(0, 110, 0), Air);
        b.step(1);
        assert_eq!(b.world.get(0, 110, 0), expected);
        assert_eq!(b.world.get(-1, 110, 0), Lava);
        assert_eq!(
            b.sounds(DeviceSound::CoolLava).len(),
            usize::from(expected == Basalt)
        );
    }
}

#[test]
fn only_the_flooded_patch_of_netherrack_hisses() {
    let mut b = Basin::new(Generator::Trials);
    b.channel(-1, 0);
    for x in [0, 2] {
        b.world.set(x, 109, 0, Netherrack);
        b.edit([x, 110, 0], Fire);
    }
    b.edit([-1, 110, 0], Water);
    b.step(5);
    assert_eq!(b.world.get(0, 110, 0), FlowingWater);
    assert_eq!(b.world.get(0, 109, 0), Netherrack);
    assert_eq!(b.world.get(2, 110, 0), Fire);
    assert_eq!(b.sounds(DeviceSound::Extinguish), [(5, [0, 110, 0])]);
    b.restart();
    b.step(1);
    assert!(b.sounds(DeviceSound::Extinguish).is_empty());
}
