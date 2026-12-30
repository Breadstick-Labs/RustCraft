//! Portable materials have one owner. A block state can also carry rotation,
//! growth, fluid, redstone power or a running machine. None of those belong
//! on a picked stack.
use crate::{ItemKey, Stack, VariantKey, item};
use rustcraft_voxel::Block;

/// Stable across palette, block and item table reorderings.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct MaterialKey {
    pub item: ItemKey,
    pub variant: Option<VariantKey>,
}

pub fn material(state: Block) -> Option<MaterialKey> {
    let stack = pick(state)?;
    Some(MaterialKey {
        item: item(stack.id)?.key,
        variant: stack.variant_key(),
    })
}

/// Direct identities come from the item definition. Seeds, buckets and doors
/// can place blocks without being one themselves.
pub const fn is_block_id(id: u16) -> bool {
    matches!(item(id), Some(def) if def.block_key.is_some())
}

// Both directions use this list. The block is the fresh state, including
// empty cages and the first stage of a plant. No row is needed for direct
// items that use their default state.
const PORTABLE: &[(u16, Block)] = &[
    (52, Block::EmptySpawner),
    (295, Block::Wheat0),
    (crate::alchemy::CARROT, Block::Carrots),
    (crate::orchard::POTATO, Block::Potatoes),
    (crate::orchard::BEETROOT_SEEDS, Block::Beetroots),
    (crate::orchard::PITCHER_POD, Block::PitcherCrop),
    (crate::orchard::TORCHFLOWER_SEEDS, Block::TorchflowerCrop),
    (crate::orchard::SWEET_BERRIES, Block::SweetBerryBush),
    (crate::orchard::COCOA_BEANS, Block::Cocoa),
    (361, Block::PumpkinStem),
    (362, Block::MelonStem),
    (372, Block::NetherWart),
    (355, Block::Bed),
    (331, Block::RedstoneWire),
    (642, Block::TripwireHook),
    (653, Block::ResinClump),
    (287, Block::Tripwire),
    (356, Block::Repeater),
    (324, Block::WoodDoor),
    (330, Block::IronDoor),
    (354, Block::Cake),
    (379, Block::BrewingStand),
    (380, Block::Cauldron),
    (338, Block::SugarCane),
];

pub fn block(stack: Stack) -> Option<Block> {
    if !stack.valid() {
        return None;
    }
    match stack.id {
        // Historical inventory items. Piston motion is machine-only.
        34 | 36 => return None,
        59 => return Some(Block::Wheat0),
        // Banners and pots apply contents after the support check.
        4257..=4272 | 4328 => return Block::from_launch_id(stack.id),
        _ => {}
    }
    if let Some(&(_, base)) = PORTABLE.iter().find(|&&(id, _)| id == stack.id) {
        if stack.meta == 0 {
            return Some(base);
        }
        return Block::from_item(base.launch_id(), stack.meta);
    }
    is_block_id(stack.id).then(|| Block::from_item(stack.id, stack.meta))?
}

pub fn pick(state: Block) -> Option<Stack> {
    use Block::*;
    if Block::is_operator_item(state.launch_id()) || state.is_air() {
        return None;
    }
    let state = state.potted_plant().unwrap_or(state);
    let family = match Block::from_launch_id(state.launch_id())? {
        Air | PistonHead | MovingPiston | Fire | NetherPortal | EndPortal | BubbleColumn
        | SoulFire | EndGateway | FrostedIce => return None,
        liquid if matches!(liquid.launch_id(), 8..=11) => return None,
        DoubleSlab => Slab,
        LitFurnace => Furnace,
        GlowingOre => RedstoneOre,
        UnlitRedstoneTorch => RedstoneTorch,
        PoweredRepeater => Repeater,
        KelpPlant => Kelp,
        TallSeagrass => Seagrass,
        AttachedMelonStem => MelonStem,
        AttachedPumpkinStem => PumpkinStem,
        other => other,
    };
    let id = match family {
        // Signs and powder snow are placed by dedicated interactions.
        StandingSign | WallSign => 323,
        OakHangingSign | OakWallHangingSign => 600,
        PowderSnow => 652,
        _ => PORTABLE
            .iter()
            .find(|(_, base)| base.launch_id() == family.launch_id())
            .map_or(family.launch_id(), |&(id, _)| id),
    };
    Stack::checked(id, state.variant().into(), 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn each_indirect_item_has_one_distinct_fresh_state_and_owner() {
        let mut ids = HashSet::new();
        let mut families = HashSet::new();
        for &(id, fresh) in PORTABLE {
            assert!(ids.insert(id) && families.insert(fresh.launch_id()));
            let s = Stack::one(id);
            assert_eq!(block(s), Some(fresh), "{s:?}");
            assert_eq!(pick(fresh), Some(s), "{fresh:?}");
            assert_eq!(material(fresh).unwrap().item, item(id).unwrap().key);
        }
        for def in crate::ITEMS {
            assert_eq!(
                is_block_id(def.id),
                Block::from_launch_id(def.id).is_some(),
                "{}",
                def.key.as_str()
            );
        }
    }

    #[test]
    fn repeater_direction_and_power_share_one_inventory_stack() {
        let stack = Stack::one(356);
        for facing in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]] {
            for powered in [false, true] {
                let pose = Block::repeater(facing, powered);
                assert_eq!(pick(pose), Some(stack));
                assert_eq!(material(pose), material(Block::Repeater));
            }
        }
    }

    #[test]
    fn a_state_change_can_preserve_material_without_erasing_different_colors() {
        for (a, b) in [
            (Block::Cauldron, Block::CauldronFull),
            (Block::Cake, Block::CakeThree),
            (Block::WoodDoor, Block::UpperOpenWoodDoor),
            (Block::Repeater, Block::PoweredRepeater),
            (Block::Wheat, Block::Wheat0),
            (Block::Furnace, Block::LitFurnace),
        ] {
            assert!(material(a).is_some());
            assert_eq!(material(a), material(b));
        }
        assert_ne!(material(Block::RedWool), material(Block::Wool));
    }
}
