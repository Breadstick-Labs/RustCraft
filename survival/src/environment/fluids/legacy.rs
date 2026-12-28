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
        let mut updates = BTreeMap::<ChunkPos, Vec<_>>::new();
        for (cell @ [x, y, z], level) in std::mem::take(&mut self.flow) {
            // Never resurrect a stale edit, or overwrite a generated block.
            // Unedited springs encode their own mouth and column on generation.
            if world.edited_block(cell) != Some(Block::FlowingLava) {
                continue;
            }
            let index = ((y - world.min_y()) as usize * WIDTH
                + z.rem_euclid(WIDTH as i32) as usize)
                * WIDTH
                + x.rem_euclid(WIDTH as i32) as usize;
            updates
                .entry(ChunkPos::at(x, z))
                .or_default()
                .push((index as u32, Block::lava(level)));
        }
        for (pos, edits) in updates {
            assert!(world.apply_edits(pos, &edits));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
