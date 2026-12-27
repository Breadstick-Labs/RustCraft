//! Pending speculative cubes are distinct from the replicated terrain.
//! Keep an accepted preview only until the mesh containing its patch is ready.
use super::{Block, ChunkPos, Desktop, Edit, Input, Stack, WIDTH, World, input, mining};
use rustcraft_survival::{
    life::{Cell, Command},
    placement,
    progress::Mode,
};

type Belt = [Option<Stack>; 9];

struct Attempt {
    sequence: u64,
    cell: Cell,
    block: Block,
    cost: Option<(usize, Stack)>,
    accepted: Option<u64>,
    patched: bool,
}

#[derive(Default)]
pub(in crate::game_app) struct Placements {
    attempts: Vec<Attempt>,
    cubes: Vec<(Cell, Block)>,
}

fn simple(block: Block) -> bool {
    // Stable, non-interactive full cubes. Machines, directional blocks,
    // falling blocks and multi-cell edits wait for the host.
    matches!(
        block,
        Block::Stone
            | Block::Grass
            | Block::Dirt
            | Block::Cobblestone
            | Block::Planks
            | Block::GoldOre
            | Block::IronOre
            | Block::CoalOre
            | Block::LapisOre
            | Block::LapisBlock
            | Block::GoldBlock
            | Block::IronBlock
            | Block::Bricks
            | Block::Obsidian
            | Block::DiamondOre
            | Block::DiamondBlock
            | Block::Netherrack
            | Block::StoneBricks
            | Block::NetherBricks
            | Block::SmoothStone
            | Block::EndStoneBricks
            | Block::Terracotta
            | Block::Sandstone
            | Block::MossyCobblestone
            | Block::EndStone
    ) || block.launch_id() == Block::Wool.launch_id()
}

impl Placements {
    fn reserve(
        &mut self,
        sequence: u64,
        cell: Cell,
        block: Block,
        cost: Option<(usize, Stack)>,
    ) -> bool {
        if self.attempts.len() >= crate::connection::MAX_PENDING
            || self.attempts.iter().any(|p| p.cell == cell)
        {
            return false;
        }
        self.attempts.push(Attempt {
            sequence,
            cell,
            block,
            cost,
            accepted: None,
            patched: false,
        });
        true
    }

    pub(in crate::game_app) fn belt(&self, actual: &Belt) -> Option<Belt> {
        if self.attempts.is_empty() {
            return None;
        }
        let mut shown = *actual;
        for p in &self.attempts {
            if let Some((slot, spent)) = p.cost
                && let Some(stack) = &mut shown[slot]
                && stack.id == spent.id
                && stack.meta == spent.meta
            {
                stack.count = stack.count.saturating_sub(1);
                if stack.count == 0 {
                    shown[slot] = None;
                }
            }
        }
        Some(shown)
    }

    fn sync(&mut self, world: &mut World) {
        self.cubes.clear();
        self.cubes
            .extend(self.attempts.iter().map(|p| (p.cell, p.block)));
        world.preview_blocks(&self.cubes);
    }

    pub(super) fn patch(&mut self, pos: ChunkPos, min_y: i32, cells: &[(u32, Block)]) {
        for p in &mut self.attempts {
            let [x, y, z] = p.cell;
            if ChunkPos::at(x, z) != pos {
                continue;
            }
            let local = |n: i32| n.rem_euclid(WIDTH as i32) as usize;
            let i = (((y - min_y) as usize * WIDTH + local(z)) * WIDTH + local(x)) as u32;
            p.patched |= cells.iter().any(|(index, _)| *index == i);
        }
    }

    pub(super) fn reconcile(
        &mut self,
        world: &mut World,
        through: u64,
        receipt: Option<(u64, Cell, Block)>,
        now: u64,
    ) {
        if self.attempts.is_empty() {
            return;
        }
        self.attempts.retain_mut(|p| {
            let exact = world.loaded_cell(p.cell).map(Block::effective);
            if through < p.sequence && exact == Some(Block::Air) {
                // A dense older snapshot may repeat the original empty cell.
                p.patched = false;
                return true;
            }
            if p.accepted.is_none() && through >= p.sequence {
                p.cost = None;
                let accepted = receipt.filter(|&(_, cell, block)| {
                    through == p.sequence && cell == p.cell && block == p.block
                });
                #[cfg(feature = "interaction-trace")]
                if p.cell == [8, 120, 5] && p.block == Block::Dirt {
                    crate::interaction::mark(
                        if accepted.is_some() {
                            "confirm"
                        } else {
                            "rollback"
                        },
                        1,
                        0,
                    );
                }
                let Some((tick, _, _)) = accepted else {
                    return false;
                };
                p.accepted = Some(tick);
            }
            if p.accepted
                .is_some_and(|tick| now.saturating_sub(tick) >= rustcraft_voxel::SOUND_WINDOW)
            {
                return false;
            }
            // A conflicting authoritative patch or an unload wins immediately.
            exact == Some(p.block) || (!p.patched && exact == Some(Block::Air))
        });
        self.sync(world);
    }

    pub(in crate::game_app) fn visible(
        &mut self,
        world: &mut World,
        scene: &crate::scene::Scene,
    ) -> &[(Cell, Block)] {
        let len = self.attempts.len();
        if len == 0 {
            return &[];
        }
        self.attempts.retain(|p| {
            let [x, _, z] = p.cell;
            world.loaded_cell(p.cell).is_some()
                && !(p.patched && scene.mesh_current(ChunkPos::at(x, z)))
        });
        if len != self.attempts.len() {
            self.sync(world);
        }
        &self.cubes
    }
}

impl Desktop {
    pub(super) fn predict_placement(&mut self, input: Input, sequence: u64) {
        let Some(Edit::Place(cell)) = input.edit else {
            return;
        };
        if !matches!(input.command, Some(Command::Use | Command::RepeatUse))
            || input::locked(&self.explorer)
            || self.explorer.mount.is_some()
            || self.explorer.interaction.resting()
            || sequence == 0
        {
            return;
        }
        let slot = usize::from(input.slot);
        let actual = &self.explorer.pack.items.belt;
        let Some(held) = self
            .remote
            .placements
            .belt(actual)
            .as_ref()
            .unwrap_or(actual)[slot]
        else {
            return;
        };
        let Some(block) = placement::block(held).filter(|b| simple(*b) && held.valid()) else {
            return;
        };
        let Some(target) = self.aimed_block() else {
            return;
        };
        let player = self.aiming_view();
        if target.destination != cell
            || !target.clear_of(&player)
            || !target.clear_of(&self.player)
            || self.world.loaded_block(cell) != Some(Block::Air)
            || !self.world.contains_y(cell[1])
            || !self.world.loaded_block(target.hit.0).is_some_and(simple)
            || !mining::clear_ray(&self.life, &mut self.world, &player, target.hit.0)
            || self.remote.peer_feet.iter().any(|feet| {
                let mut other = self.player;
                other.feet = *feet;
                !target.clear_of(&other)
            })
        {
            return;
        }
        let cost = (self.explorer.mode != Mode::Creative).then_some((slot, held));
        if self.remote.placements.reserve(sequence, cell, block, cost) {
            self.remote.placements.sync(&mut self.world);
            #[cfg(feature = "interaction-trace")]
            if cell == [8, 120, 5] && block == Block::Dirt {
                crate::interaction::mark("predict", 1, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Cell = [0, 100, 0];
    const B: Cell = [0, 100, 1];

    #[test]
    fn previews_are_only_stable_full_cubes() {
        assert!(simple(Block::Dirt));
        assert!(!simple(Block::CobbledDeepslateWall));
        assert!(!simple(Block::StrippedOakWood));
        assert!(!simple(Block::Chest));
        assert!(!simple(Block::Sand));
        for &b in Block::ALL {
            if simple(b) {
                assert!(rustcraft_voxel::shape::item(b).full(), "{b:?}");
            }
        }
    }

    fn world() -> World {
        let mut world = World::with_generator(7, rustcraft_voxel::Generator::End);
        for [x, y, z] in [A, B] {
            assert_eq!(world.get(x, y, z), Block::Air);
        }
        world
    }

    #[test]
    fn ack_only_retires_its_prefix_and_rejection_restores_the_count() {
        let mut w = world();
        let mut p = Placements::default();
        let mut belt = [None; 9];
        let stack = Stack {
            count: 2,
            ..Stack::one(3)
        };
        belt[2] = Some(stack);
        assert!(p.reserve(2, A, Block::Dirt, Some((2, stack))));
        assert!(!p.reserve(3, A, Block::Dirt, Some((2, stack))));
        assert!(p.reserve(4, B, Block::Dirt, Some((2, stack))));
        p.sync(&mut w);
        assert_eq!(p.belt(&belt).unwrap()[2], None);
        let pos = ChunkPos::at(0, 0);
        let index = ((A[1] - w.min_y()) as usize * WIDTH * WIDTH) as u32;
        p.patch(pos, w.min_y(), &[(index, Block::Air)]);
        p.reconcile(&mut w, 1, None, 1);
        assert!(!p.attempts[0].patched);
        assert_eq!(p.belt(&belt).unwrap()[2], None);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        p.reconcile(&mut w, 2, None, 2);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert_eq!(w.loaded_block(B), Some(Block::Dirt));
        assert_eq!(p.belt(&belt).unwrap()[2], Some(Stack::one(3)));
        assert_eq!(belt[2], Some(stack));
        // Same block but the host placed at another position.
        p.reconcile(&mut w, 4, Some((3, A, Block::Dirt)), 3);
        assert_eq!(w.loaded_block(B), Some(Block::Air));
        assert!(p.belt(&belt).is_none());
    }

    #[test]
    fn simultaneous_placement_never_replaces_a_peers_authoritative_edit() {
        for block in [Block::Stone, Block::Dirt] {
            let mut w = world();
            let mut p = Placements::default();
            p.reserve(2, A, Block::Dirt, Some((0, Stack::one(3))));
            p.sync(&mut w);
            let pos = ChunkPos::at(0, 0);
            let patch = [(((A[1] - w.min_y()) as usize * WIDTH * WIDTH) as u32, block)];
            assert!(w.apply_edits(pos, &patch));
            p.patch(pos, w.min_y(), &patch);
            p.reconcile(&mut w, 2, None, 3);
            assert!(p.attempts.is_empty());
            assert_eq!(w.loaded_block(A), Some(block));
        }
    }

    #[test]
    fn accepted_preview_bridges_delayed_patch_without_spending_twice() {
        let mut w = world();
        let mut p = Placements::default();
        p.reserve(2, A, Block::Dirt, Some((0, Stack::one(3))));
        p.sync(&mut w);
        p.reconcile(&mut w, 2, Some((1, A, Block::Dirt)), 1);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        assert_eq!(w.loaded_cell(A).unwrap().effective(), Block::Air);
        assert!(p.attempts[0].cost.is_none());
        p.reconcile(&mut w, 4, None, 1 + rustcraft_voxel::SOUND_WINDOW);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert!(p.cubes.is_empty());
    }

    #[test]
    fn outstanding_previews_are_bounded_and_reset_with_the_session() {
        let mut p = Placements::default();
        let mut w = world();
        for i in 0..=crate::connection::MAX_PENDING {
            assert_eq!(
                p.reserve(i as u64 + 1, [i as i32, 100, 0], Block::Dirt, None),
                i < crate::connection::MAX_PENDING
            );
        }
        p.sync(&mut w);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        w.preview_blocks(&[]);
        p = Placements::default();
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert!(p.attempts.is_empty());
    }
}
