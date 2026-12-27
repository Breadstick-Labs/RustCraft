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
    support: Option<Cell>,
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

impl Attempt {
    fn supported(&self, world: &World, earlier: &[(Cell, Block)]) -> bool {
        self.support.is_none_or(|base| {
            earlier.iter().any(|&(cell, _)| cell == base)
                || world
                    .loaded_cell(base)
                    .is_some_and(|b| simple(b.effective()))
        })
    }

    fn debit(&self, shown: &mut Belt) -> bool {
        let Some((slot, spent)) = self.cost else {
            return true;
        };
        let Some(stack) = &mut shown[slot] else {
            return false;
        };
        if stack.id != spent.id || stack.meta != spent.meta || stack.count == 0 {
            return false;
        }
        stack.count -= 1;
        if stack.count == 0 {
            shown[slot] = None;
        }
        true
    }
}

impl Placements {
    fn reserve(
        &mut self,
        sequence: u64,
        cell: Cell,
        block: Block,
        support: Option<Cell>,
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
            support,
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
            p.debit(&mut shown);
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
        belt: &Belt,
    ) -> bool {
        let len = self.attempts.len();
        if len == 0 {
            return false;
        }
        // Rebuild in press order, without consulting the previous overlay.
        // A refused parent invalidates its children, not unrelated actions.
        let mut available = *belt;
        self.cubes.clear();
        self.attempts.retain_mut(|p| {
            let exact = world.loaded_cell(p.cell).map(Block::effective);
            if through < p.sequence {
                // A dense older snapshot may repeat the original empty cell.
                p.patched = false;
                if !p.supported(world, &self.cubes)
                    || exact != Some(Block::Air)
                    || !p.debit(&mut available)
                {
                    return false;
                }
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
            p.patched |= exact == Some(p.block);
            // Once patched, the overlay is strictly a visual bridge. Its
            // lifetime depends on terrain publication, never audio age.
            let waiting = p.accepted.is_none_or(|tick| now.saturating_sub(tick) < 40);
            if exact == Some(p.block) || (!p.patched && waiting && exact == Some(Block::Air)) {
                self.cubes.push((p.cell, p.block));
                return true;
            }
            false
        });
        world.preview_blocks(&self.cubes);
        len != self.attempts.len()
    }

    fn retire(&mut self, world: &mut World, scene: &crate::scene::Scene) -> bool {
        let len = self.attempts.len();
        if len == 0 {
            return false;
        }
        let mut lost_support = false;
        self.cubes.clear();
        self.attempts.retain(|p| {
            if world.loaded_cell(p.cell).is_none()
                || (p.accepted.is_none() && !p.supported(world, &self.cubes))
            {
                lost_support = true;
                return false;
            }
            if p.patched && scene.cell_current(p.cell) {
                return false;
            }
            self.cubes.push((p.cell, p.block));
            true
        });
        if len != self.attempts.len() {
            world.preview_blocks(&self.cubes);
        }
        lost_support
    }
}

impl super::RemoteView {
    pub(in crate::game_app) fn owner_reset(&mut self, epoch: u64) -> bool {
        if self.resolved.epoch == epoch {
            return false;
        }
        self.placements = Default::default();
        self.pack = Default::default();
        true
    }

    pub(in crate::game_app) fn owner_step(
        &mut self,
        result: rustcraft_net::Resolution,
        placed: Option<rustcraft_net::EditReceipt>,
        world: &mut World,
        now: u64,
        actor: &super::Explorer,
    ) {
        self.resolved = result;
        self.mining = Default::default();
        self.mining_cell = actor.mining_cell();
        self.placements.reconcile(
            world,
            result.through,
            placed.and_then(|p| Block::from_state_id(p.state).map(|b| (p.tick, p.cell, b))),
            now,
            &actor.pack.items.belt,
        );
    }

    pub(in crate::game_app) fn visible_previews(
        &mut self,
        world: &mut World,
        scene: &crate::scene::Scene,
    ) -> &[(Cell, Block)] {
        if self.placements.retire(world, scene) {
            // Terrain can evict a column between two network updates.
            self.motion.correct();
            self.offset = Default::default();
        }
        &self.placements.cubes
    }
}

impl Desktop {
    pub(in crate::game_app) fn predict_placement(&mut self, input: Input, sequence: u64) {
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
        if self
            .remote
            .placements
            .reserve(sequence, cell, block, Some(target.hit.0), cost)
        {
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
        assert!(p.reserve(2, A, Block::Dirt, None, Some((2, stack))));
        assert!(!p.reserve(3, A, Block::Dirt, None, Some((2, stack))));
        assert!(p.reserve(4, B, Block::Dirt, None, Some((2, stack))));
        p.sync(&mut w);
        assert_eq!(p.belt(&belt).unwrap()[2], None);
        let pos = ChunkPos::at(0, 0);
        let index = ((A[1] - w.min_y()) as usize * WIDTH * WIDTH) as u32;
        p.patch(pos, w.min_y(), &[(index, Block::Air)]);
        p.reconcile(&mut w, 1, None, 1, &belt);
        assert!(!p.attempts[0].patched);
        assert_eq!(p.belt(&belt).unwrap()[2], None);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        p.reconcile(&mut w, 2, None, 2, &belt);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert_eq!(w.loaded_block(B), Some(Block::Dirt));
        assert_eq!(p.belt(&belt).unwrap()[2], Some(Stack::one(3)));
        assert_eq!(belt[2], Some(stack));
        // Same block but the host placed at another position.
        p.reconcile(&mut w, 4, Some((3, A, Block::Dirt)), 3, &belt);
        assert_eq!(w.loaded_block(B), Some(Block::Air));
        assert!(p.belt(&belt).is_none());
    }

    #[test]
    fn simultaneous_placement_never_replaces_a_peers_authoritative_edit() {
        let belt = [None; 9];
        for block in [Block::Stone, Block::Dirt] {
            let mut w = world();
            let mut p = Placements::default();
            p.reserve(2, A, Block::Dirt, None, Some((0, Stack::one(3))));
            p.sync(&mut w);
            let pos = ChunkPos::at(0, 0);
            let patch = [(((A[1] - w.min_y()) as usize * WIDTH * WIDTH) as u32, block)];
            assert!(w.apply_edits(pos, &patch));
            p.patch(pos, w.min_y(), &patch);
            p.reconcile(&mut w, 2, None, 3, &belt);
            assert!(p.attempts.is_empty());
            assert_eq!(w.loaded_block(A), Some(block));
        }
    }

    #[test]
    fn accepted_preview_bridges_delayed_patch_without_spending_twice() {
        let belt = [None; 9];
        let mut w = world();
        let mut p = Placements::default();
        p.reserve(2, A, Block::Dirt, None, Some((0, Stack::one(3))));
        p.sync(&mut w);
        p.reconcile(&mut w, 2, Some((1, A, Block::Dirt)), 1, &belt);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        assert_eq!(w.loaded_cell(A).unwrap().effective(), Block::Air);
        assert!(p.attempts[0].cost.is_none());
        p.reconcile(&mut w, 4, None, 1 + rustcraft_voxel::SOUND_WINDOW, &belt);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        p.reconcile(&mut w, 5, None, 41, &belt);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert!(p.cubes.is_empty());
    }

    #[test]
    fn refusal_prunes_only_dependent_support_and_reconciles_newer_costs() {
        let mut w = world();
        let mut p = Placements::default();
        let other = [2, 100, 2];
        let mut belt = [None; 9];
        let three = Stack {
            count: 3,
            ..Stack::one(3)
        };
        belt[0] = Some(three);
        let cost = Some((0, three));
        assert!(p.reserve(1, A, Block::Dirt, None, cost));
        assert!(p.reserve(2, B, Block::Dirt, Some(A), cost));
        assert!(p.reserve(3, other, Block::Dirt, None, cost));
        p.sync(&mut w);
        assert!(p.reconcile(&mut w, 1, None, 10, &belt));
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert_eq!(w.loaded_block(B), Some(Block::Air));
        assert_eq!(w.loaded_block(other), Some(Block::Dirt));
        assert_eq!(p.belt(&belt).unwrap()[0].unwrap().count, 2);
        belt[0] = Some(Stack::one(1));
        assert!(p.reconcile(&mut w, 2, None, 11, &belt));
        assert_eq!(w.loaded_block(other), Some(Block::Air));
        assert!(p.belt(&belt).is_none());
    }

    #[test]
    fn terrain_eviction_discards_children_in_the_neighboring_column_before_another_reply() {
        let mut w = world();
        let parent = [-1, 100, 0];
        w.set(-1, 100, 0, Block::Air);
        let mut p = Placements::default();
        p.reserve(1, parent, Block::Dirt, None, None);
        p.reserve(2, A, Block::Dirt, Some(parent), None);
        p.reserve(3, B, Block::Dirt, Some(A), None);
        p.sync(&mut w);
        assert_eq!(w.loaded_block(B), Some(Block::Dirt));
        w.unload(ChunkPos::at(-1, 0));
        assert!(p.retire(&mut w, &Default::default()));
        assert!(p.cubes.is_empty());
        assert_eq!(w.loaded_block(B), Some(Block::Air));
    }

    #[test]
    fn publication_can_take_longer_than_the_sound_window() {
        let mut w = world();
        let mut p = Placements::default();
        assert!(p.reserve(2, A, Block::Dirt, None, None));
        w.set(A[0], A[1], A[2], Block::Dirt);
        p.reconcile(&mut w, 2, Some((1, A, Block::Dirt)), 50, &[None; 9]);
        assert!(p.attempts[0].patched);
        assert_eq!(p.cubes, [(A, Block::Dirt)]);
        assert!(!p.reconcile(&mut w, 3, None, 200, &[None; 9]));
        w.set(A[0], A[1], A[2], Block::Air);
        assert!(p.reconcile(&mut w, 4, None, 201, &[None; 9]));
        assert!(p.cubes.is_empty());
    }

    #[test]
    fn private_preview_is_removed_before_the_owner_and_guests_step() -> anyhow::Result<()> {
        use rustcraft_net::SlotState;
        use rustcraft_survival::life::{Explorer, Life};
        use rustcraft_voxel::player::Player;

        let mut slot = SlotState {
            world: &mut World::new(42),
            player: &mut Player::new(42),
            explorer: &mut Explorer::default(),
            life: &mut Life::default(),
            parked: &mut Default::default(),
            other_life: &mut Default::default(),
        };
        slot.player.relocate([8.5, 120., 8.5]);
        for z in 3..=9 {
            slot.world.set(8, 119, z, Block::Stone);
            for y in 120..=123 {
                slot.world.set(8, y, z, Block::Air);
            }
        }
        let support = [8, 121, 4];
        let destination = [8, 121, 5];
        slot.world.set(8, 121, 4, Block::Stone);
        slot.explorer.pack.items.belt[0] = Some(Stack::one(3));
        let mut driver = slot.open()?;
        let press = Input {
            edit: Some(Edit::Place(destination)),
            command: Some(Command::Use),
            ..Default::default()
        };
        let mut remote = super::super::RemoteView::default();
        let first = driver.submit(press)?;
        let next = driver.submit(press)?;
        remote.placements.reserve(
            first,
            destination,
            Block::Dirt,
            Some(support),
            Some((0, Stack::one(3))),
        );
        remote.placements.sync(slot.world);
        assert_eq!(slot.world.loaded_block(destination), Some(Block::Dirt));
        assert_eq!(slot.world.loaded_cell(destination), Some(Block::Air));
        assert_eq!(slot.explorer.pack.items.belt[0], Some(Stack::one(3)));
        let tick = slot.advance(&mut driver);
        assert_eq!(tick.effects.owner_resolution.through, first);
        assert_eq!(tick.effects.owner_placement.unwrap().cell, destination);
        assert_eq!(slot.world.loaded_cell(destination), Some(Block::Dirt));
        assert_eq!(slot.explorer.pack.items.belt[0], None);
        remote.owner_step(
            tick.effects.owner_resolution,
            tick.effects.owner_placement,
            slot.world,
            slot.life.time,
            slot.explorer,
        );
        assert!(remote.placements.attempts[0].patched);
        let retry = slot.advance(&mut driver);
        assert_eq!(retry.effects.owner_resolution.through, next);
        assert!(retry.effects.owner_placement.is_none());
        assert_eq!(slot.world.loaded_cell([8, 121, 6]), Some(Block::Air));
        Ok(())
    }

    #[test]
    fn outstanding_previews_are_bounded_and_reset_with_the_session() {
        let mut p = Placements::default();
        let mut w = world();
        for i in 0..=crate::connection::MAX_PENDING {
            assert_eq!(
                p.reserve(i as u64 + 1, [i as i32, 100, 0], Block::Dirt, None, None),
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
