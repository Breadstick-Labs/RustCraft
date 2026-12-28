//! Old checkpoints used the same auxiliary table for water and lava.
//! Decode it once, before the first terrain view, without loading columns.
use super::*;
use rustcraft_voxel::{ChunkPos, WIDTH};
use serde::Deserializer;

pub(in crate::environment) fn levels<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<Cell, u8>, D::Error> {
    let levels: BTreeMap<Cell, u8> = entries::deserialize(d)?;
    if let Some((cell, level)) = levels.iter().find(|(_, l)| !(1..=8).contains(*l)) {
        return Err(serde::de::Error::custom(format!(
            "invalid saved fluid distance {level} at {cell:?}"
        )));
    }
    Ok(levels)
}

impl Environment {
    /// Pair simulation and terrain before sending overlays or rendering an
    /// opened slot. Deadlines stay on their saved clocks. No placement events.
    pub fn restore_terrain(&mut self, world: &mut World) {
        if self.migrate_1_2 {
            self.upgrade_states(world);
        }
        if self.flow.is_empty() {
            return;
        }
        let mut columns = BTreeMap::<ChunkPos, Vec<_>>::new();
        for (cell @ [x, y, z], level) in std::mem::take(&mut self.flow) {
            if world.contains_y(y) {
                columns
                    .entry(ChunkPos::at(x, z))
                    .or_default()
                    .push((cell, Block::lava(level)));
            }
        }
        for (pos, cells) in columns {
            let mut generated = None;
            let mut edits = Vec::new();
            for (cell @ [x, y, z], next) in cells {
                let [u, v] = [x, z].map(|n| n.rem_euclid(WIDTH as i32) as usize);
                match world.edited_block(cell) {
                    Some(Block::FlowingLava) => {}
                    Some(_) => continue,
                    None => {
                        // A spring could switch from fall to flow without a
                        // terrain edit. Inspect a cold column once and discard
                        // it without admitting it to the running world.
                        if x.unsigned_abs() >= 16_000_000 || z.unsigned_abs() >= 16_000_000 {
                            continue;
                        }
                        let column = world.loaded(pos).unwrap_or_else(|| {
                            generated
                                .get_or_insert_with(|| world.generator().column(world.seed(), pos))
                        });
                        let old = column.get_signed(u, y, v);
                        if old.launch_id() != 10 || old == next {
                            continue;
                        }
                    }
                }
                let index = ((y - world.min_y()) as usize * WIDTH + v) * WIDTH + u;
                edits.push((index as u32, next));
            }
            if !edits.is_empty() {
                assert!(world.apply_edits(pos, &edits));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn old_spring_levels_override_the_generator_only_when_they_differ() {
        // A change from flow to fall (or back) used to leave terrain
        // at ID 15. Only the checkpoint could tell the two apart.
        for (seed, p, natural, changed) in [
            (
                (-5_980_818_903_672_030_633_i64) as u64,
                [-895, 12, 433],
                8,
                2,
            ),
            (64, [-1057, -39, 323], 2, 8),
        ] {
            let [x, y, z] = p;
            let pos = ChunkPos::at(x, z);
            for loaded in [false, true] {
                for level in [changed, natural] {
                    let mut world = World::with_generator(
                        seed,
                        rustcraft_voxel::Generator::WatershedsWilderness,
                    );
                    if loaded {
                        assert_eq!(world.get(x, y, z), Block::lava(natural));
                    }
                    let mut env = Environment::default();
                    env.flow.insert(p, level);
                    env.flow.insert([x, world.max_y() - 1, z], 6);
                    env.flow.insert([x, i32::MIN, z], 6);
                    env.flow.insert([i32::MAX, y, i32::MIN], 6);
                    env.restore_terrain(&mut world);
                    assert!(env.flow.is_empty());
                    assert_eq!(world.loaded_count(), usize::from(loaded));
                    assert_eq!(world.column_edit_count(pos), usize::from(level != natural));
                    assert_eq!(world.get(x, y, z), Block::lava(level));
                    let mut saved = Vec::new();
                    world.snapshot().write_to(&mut saved).unwrap();
                    let mut reopened = World::from_bytes(&saved).unwrap();
                    env.restore_terrain(&mut reopened);
                    assert_eq!(reopened.get(x, y, z), Block::lava(level));
                }
            }
        }
    }

    #[test]
    fn old_flow_table_is_consumed_once_across_both_record_widths() {
        for (g, y) in [
            (Generator::Launch, 91),
            (Generator::Trials, -27),
            (Generator::TallNether, 48),
        ] {
            let mut world = World::with_generator(64, g);
            for (x, b) in [
                (-18, Block::FlowingWater),
                (-17, Block::FlowingLava),
                (-16, Block::FlowingLava),
                (-15, Block::WetSlab),
                (-14, Block::FlowingLava),
                (-13, Block::Lava),
                (-12, Block::Glass),
            ] {
                world.set(x, y, -1, b);
            }
            let mut original = vec![];
            world.snapshot().write_to(&mut original).unwrap();
            let mut old = serde_json::to_value(Environment::default()).unwrap();
            old.as_object_mut().unwrap().remove("migrate_1_2");
            old["flow"] = json!([
                [[-18, y, -1], 5],
                [[-17, y, -1], 6],
                [[-16, y, -1], 8],
                [[-12, y, -1], 1]
            ]);
            old["lava"] = json!([[27, [-16, y, -1]]]);
            old["water"] = json!([[13, [-18, y, -1]]]);
            let mut env: Environment = serde_json::from_value(old.clone()).unwrap();
            world = World::from_bytes(&original).unwrap();
            world.column(ChunkPos::at(-16, -1));
            env.restore_terrain(&mut world);
            assert_eq!(world.loaded_count(), 1);
            assert_eq!(world.loaded_block([-16, y, -1]), Some(Block::FallingLava));
            assert_eq!(env.lava.deadline([-16, y, -1]), Some(27));
            assert_eq!(env.water.deadline([-18, y, -1]), Some(13));
            assert!(env.flow.is_empty());
            let mut saved = vec![];
            world.snapshot().write_to(&mut saved).unwrap();
            world = World::from_bytes(&saved).unwrap();
            env = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
            env.restore_terrain(&mut world);
            assert_eq!(world.loaded_count(), 0);
            assert_eq!(world.seed(), 64);
            for (x, b) in [
                (-18, Block::WaterFlow5),
                (-17, Block::LavaFlow6),
                (-16, Block::FallingLava),
                (-15, Block::WetSlab),
                (-14, Block::FlowingLava),
                (-13, Block::Lava),
                (-12, Block::Glass),
            ] {
                assert_eq!(world.edited_block([x, y, -1]), Some(b));
            }
            assert_eq!(
                World::from_bytes(&original)
                    .unwrap()
                    .edited_block([-16, y, -1]),
                Some(Block::FlowingLava)
            );
            for invalid in [0, 9, 255] {
                old["flow"] = json!([[[-17, y, -1], invalid]]);
                assert!(
                    serde_json::from_value::<Environment>(old.clone())
                        .unwrap_err()
                        .to_string()
                        .contains("fluid distance")
                );
            }
        }
    }
}
