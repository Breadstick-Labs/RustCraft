//! Pending speculative cubes are distinct from the replicated terrain.
//! Keep an accepted preview only until the mesh containing its patch is ready.
use super::{Block, Desktop, Edit, Input, Stack, World, input};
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
}

#[derive(Default)]
pub(in crate::game_app) struct Placements {
    attempts: Vec<Attempt>,
    // Confirmed cubes can still need temporary geometry until publication.
    // They carry no reservation and never enter World::preview_blocks.
    draw_only: Vec<(Cell, Block)>,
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
    // Both callers select the receipt for the host's resolved input.
    // Match its local sample here. Coalescing allows several samples
    // to share a packet, so the two sequence numbers can differ.
    #[cfg(any(test, feature = "interaction-trace"))]
    fn confirmed(&self, through: u64, receipt: Option<rustcraft_net::EditReceipt>) -> bool {
        self.sequence == through
            && receipt.is_some_and(|r| r.cell == self.cell && r.state == self.block.state_id())
    }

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
        // The caller has already verified that this cell is air again.
        self.draw_only.retain(|&(at, _)| at != cell);
        if self.attempts.len() + self.draw_only.len() >= crate::connection::MAX_PENDING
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

    pub(super) fn suspend(&mut self, world: &mut World) {
        // Private pause and LAN chat cancel pending controls. Geometry
        // covering already committed terrain still belongs to this scene.
        self.attempts.clear();
        self.cubes.clear();
        world.preview_blocks(&[]);
    }

    // Report the outcome of the action separately from the current terrain.
    #[cfg(feature = "interaction-trace")]
    pub(in crate::game_app) fn trace_outcome(
        &self,
        through: u64,
        receipt: Option<rustcraft_net::EditReceipt>,
    ) {
        for p in &self.attempts {
            if p.sequence <= through && p.cell == [8, 120, 5] && p.block == Block::Dirt {
                let placed = p.confirmed(through, receipt);
                crate::interaction::mark(if placed { "confirm" } else { "rollback" }, 1, 0);
            }
        }
    }

    // Once terrain takes over, temporary faces own no collision. Changing
    // those faces must never reset a stride or discard an unsent control.
    // Motion replays against the new terrain regardless of mesh timing.
    fn retain_faces(&mut self, world: &World, current: impl Fn(Cell) -> bool) {
        self.draw_only.retain(|&(cell, block)| {
            world.loaded_cell(cell).map(Block::effective) == Some(block) && !current(cell)
        });
    }

    // Only a change to support invalidates motion. Losing a reservation
    // to the same confirmed cube still leaves the player standing on it.
    pub(super) fn reconcile(&mut self, world: &mut World, through: u64, belt: &Belt) -> bool {
        self.cubes.clear();
        self.retain_faces(world, |_| false);
        if self.attempts.is_empty() {
            return false;
        }
        let mut lost_support = false;
        // Rebuild in press order, without consulting the previous overlay.
        // A refused parent invalidates its children, not unrelated actions.
        let mut available = *belt;
        self.attempts.retain(|p| {
            let exact = world.loaded_cell(p.cell).map(Block::effective);
            if exact == Some(p.block) {
                // Whether we won or another player got there first, real
                // terrain now supplies collision. Release our reservation.
                self.draw_only.push((p.cell, p.block));
                return false;
            }
            // The host prioritizes the resolved cell in this view. A
            // successful placement followed by a break can leave Air
            // unchanged, with no delta to come. Only unresolved presses
            // can still supply predicted collision or spend a belt item.
            if p.sequence > through
                && exact == Some(Block::Air)
                && p.supported(world, &self.cubes)
                && p.debit(&mut available)
            {
                self.cubes.push((p.cell, p.block));
                return true;
            }
            lost_support = true;
            false
        });
        world.preview_blocks(&self.cubes);
        lost_support
    }

    fn retire(&mut self, world: &mut World, current: impl Fn(Cell) -> bool) -> bool {
        self.cubes.clear();
        let len = self.attempts.len();
        if len == 0 && self.draw_only.is_empty() {
            return false;
        }
        self.attempts.retain(|p| {
            if world.loaded_cell(p.cell).map(Block::effective) != Some(Block::Air)
                || !p.supported(world, &self.cubes)
            {
                return false;
            }
            self.cubes.push((p.cell, p.block));
            true
        });
        let lost_support = len != self.attempts.len();
        if lost_support {
            world.preview_blocks(&self.cubes);
        }
        self.retain_faces(world, current);
        self.cubes.extend_from_slice(&self.draw_only);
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
        world: &mut World,
        actor: &super::Explorer,
    ) {
        self.resolved = result;
        self.mining = Default::default();
        self.mining_cell = actor.mining_cell();
        self.placements
            .reconcile(world, result.through, &actor.pack.items.belt);
    }

    pub(in crate::game_app) fn visible_previews(
        &mut self,
        world: &mut World,
        scene: &crate::scene::Scene,
    ) -> &[(Cell, Block)] {
        if self
            .placements
            .retire(world, |cell| scene.cell_current(cell))
        {
            // Terrain can evict a column between two network updates.
            self.motion.correct();
            self.offset = Default::default();
        }
        &self.placements.cubes
    }
}

// Held Use stops at the first animal. A fresh press may interact with
// it or place a block, so leave that decision to the host. In both
// cases the click and its original placement hint still go through.
fn clear_for_use(
    life: &super::Life,
    remote: Option<&[super::ActorView]>,
    world: &mut World,
    player: &super::Player,
    hit: (Cell, Cell),
) -> bool {
    if let Some(actors) = remote {
        return super::ActorView::nearest(actors, world, player, Some(hit.0)).is_none();
    }
    let aim = rustcraft_survival::life::Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        slot: player.slot,
        hit: Some(hit),
        can_place: true,
    };
    life.animal_target(world, aim, Some(player)).is_none()
}

impl Desktop {
    pub(in crate::game_app) fn predict_placement(&mut self, input: Input, sequence: u64) {
        let Some(Edit::Place(cell)) = input.edit else {
            return;
        };
        if !matches!(input.command, Some(Command::Use | Command::RepeatUse))
            // Reservations debit the belt only. A picked-up main block has
            // no part in an ongoing offhand placement.
            || self.explorer.interaction.hand == rustcraft_survival::life::Hand::Off && matches!(input.command, Some(Command::RepeatUse))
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
        let player = self.press_view(input.slot, Some(input.descend));
        let Some(target) = self.aimed_block_in(&player, false) else {
            return;
        };
        if target.destination != cell
            || !target.clear_of(&player)
            || !target.clear_of(&self.player)
            || self.world.loaded_block(cell) != Some(Block::Air)
            || !self.world.contains_y(cell[1])
            || !self.world.loaded_block(target.hit.0).is_some_and(simple)
            || !clear_for_use(
                &self.life,
                self.online.playing.then_some(&self.subjects),
                &mut self.world,
                &player,
                target.hit,
            )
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
    use rustcraft_voxel::{ChunkPos, WIDTH};

    const A: Cell = [0, 100, 0];
    const B: Cell = [0, 100, 1];

    #[test]
    fn a_small_animals_head_can_take_use_above_its_attack_bounds() {
        use rustcraft_survival::life::{Body, Creature, Life};
        use rustcraft_voxel::{Generator, player::Player};
        let mut world = World::with_generator(79, Generator::End);
        let mut p = Player::new(79);
        p.relocate([0.5, 118., 3.5]);
        p.yaw = 0.;
        p.pitch = -0.22;
        let mut life = Life::default();
        life.entity([0.5, 118., 1.5], Body::Creature(Creature::Pig), 10);
        let empty = Life::default();
        let actors = life.visible(p.feet);
        assert_eq!(actors.len(), 1);
        world.set(0, 118, -1, Block::Stone);
        let hit = placement::target(&mut world, &p, Some(Stack::one(3)))
            .unwrap()
            .hit;
        assert_eq!(hit.0, [0, 118, -1]);
        let eye = p.eye().to_array();
        let dir = p.forward().to_array();
        let reach = rustcraft_voxel::player::surface_distance(&mut world, hit.0, eye, dir).unwrap();
        assert!(life.creature_target(eye, dir, reach).is_none());
        assert!(!clear_for_use(&empty, Some(&actors), &mut world, &p, hit));
        assert!(!clear_for_use(&life, None, &mut world, &p, hit));
        assert!(clear_for_use(&empty, None, &mut world, &p, hit));
        assert!(clear_for_use(&life, Some(&[]), &mut world, &p, hit));
    }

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
        assert!(w.apply_edits(pos, &[(index, Block::Air)]));
        p.reconcile(&mut w, 1, &belt);
        assert_eq!(p.belt(&belt).unwrap()[2], None);
        assert_eq!(w.loaded_block(A), Some(Block::Dirt));
        p.reconcile(&mut w, 2, &belt);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert_eq!(w.loaded_block(B), Some(Block::Dirt));
        assert_eq!(p.belt(&belt).unwrap()[2], Some(Stack::one(3)));
        assert_eq!(belt[2], Some(stack));
        // The host changed a different position, leaving B empty.
        p.reconcile(&mut w, 4, &belt);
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
            p.reconcile(&mut w, 2, &belt);
            assert!(p.attempts.is_empty());
            assert_eq!(w.loaded_block(A), Some(block));
        }
    }

    #[test]
    fn a_peers_identical_block_covers_only_the_mesh_gap_and_never_restores_collision() {
        for through in [1, 2] {
            for next in [
                None,
                Some(Block::Air),
                Some(Block::Stone),
                Some(Block::Dirt),
            ] {
                let mut w = world();
                let mut p = Placements::default();
                let mut belt = [None; 9];
                belt[0] = Some(Stack::one(3));
                assert!(p.reserve(2, A, Block::Dirt, None, Some((0, Stack::one(3)))));
                p.sync(&mut w);
                assert_eq!(p.belt(&belt).unwrap()[0], None);
                w.set(A[0], A[1], A[2], Block::Dirt);
                assert!(!p.reconcile(&mut w, through, &belt));
                assert!(p.belt(&belt).is_none());
                assert!(p.attempts.is_empty());
                assert!(!p.retire(&mut w, |_| false));
                assert_eq!(p.cubes, [(A, Block::Dirt)]);
                // The target changes before the old mesh job completes.
                if let Some(block) = next {
                    w.set(A[0], A[1], A[2], block);
                } else {
                    w.unload(ChunkPos::at(A[0], A[2]));
                }
                assert_eq!(w.loaded_block(A), next);
                // A changed cell or matching mesh ends only the visual cover.
                assert!(!p.retire(&mut w, |_| next == Some(Block::Dirt)));
                assert_eq!(w.loaded_block(A), next);
                assert!(p.cubes.is_empty() && p.draw_only.is_empty());
            }
        }
    }

    #[test]
    fn losing_to_identical_support_keeps_the_next_cube_but_a_hole_removes_both() {
        let mut w = world();
        let mut p = Placements::default();
        let mut belt = [None; 9];
        let stack = Stack {
            count: 2,
            ..Stack::one(3)
        };
        belt[0] = Some(stack);
        let cost = Some((0, stack));
        assert!(p.reserve(1, A, Block::Dirt, None, cost));
        assert!(p.reserve(2, B, Block::Dirt, Some(A), cost));
        p.sync(&mut w);
        w.set(A[0], A[1], A[2], Block::Dirt);
        assert!(!p.reconcile(&mut w, 1, &belt));
        assert_eq!(p.belt(&belt).unwrap()[0], Some(Stack::one(3)));
        assert!(!p.retire(&mut w, |_| false));
        assert_eq!(p.cubes.len(), 2);
        // Before the new mesh arrives the server removes the support.
        // There may be no further movement reply before this draw.
        w.set(A[0], A[1], A[2], Block::Air);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert!(p.retire(&mut w, |_| false));
        assert!(p.cubes.is_empty() && p.draw_only.is_empty());
        assert_eq!(w.loaded_block(B), Some(Block::Air));
        assert!(p.belt(&belt).is_none());
    }

    #[test]
    fn matching_visuals_share_the_limit_and_release_their_slots_on_publication() {
        let mut w = world();
        let mut p = Placements::default();
        for i in 0..crate::connection::MAX_PENDING {
            let cell = [i as i32, 100, 0];
            assert!(p.reserve(i as u64 + 1, cell, Block::Dirt, None, None));
            w.set(cell[0], cell[1], cell[2], Block::Dirt);
        }
        assert!(!p.reconcile(&mut w, 0, &[None; 9]));
        assert!(p.attempts.is_empty());
        assert_eq!(p.draw_only.len(), crate::connection::MAX_PENDING);
        assert!(!p.reserve(9, B, Block::Dirt, None, None));
        assert!(!p.retire(&mut w, |cell| cell == A));
        assert!(p.reserve(9, B, Block::Dirt, None, None));
        assert!(!p.reserve(10, [1, 100, 1], Block::Dirt, None, None));
    }

    #[test]
    fn opening_a_local_menu_cancels_only_uncommitted_placements() {
        let mut w = world();
        let mut remote = super::super::RemoteView::default();
        assert!(remote.placements.reserve(1, A, Block::Dirt, None, None));
        assert!(remote.placements.reserve(2, B, Block::Dirt, Some(A), None));
        w.set(A[0], A[1], A[2], Block::Dirt);
        assert!(!remote.placements.reconcile(&mut w, 1, &[None; 9]));
        assert_eq!(w.loaded_block(B), Some(Block::Dirt));
        remote.cancel_local(&mut w);
        assert_eq!(w.loaded_block(B), Some(Block::Air));
        assert!(!remote.placements.retire(&mut w, |_| false));
        assert_eq!(remote.placements.cubes, [(A, Block::Dirt)]);
        assert!(!remote.placements.retire(&mut w, |_| true));
        assert!(remote.placements.cubes.is_empty());
    }

    #[test]
    fn a_new_body_at_the_same_place_never_inherits_an_unpublished_peer_cube() {
        let mut w = world();
        let mut remote = super::super::RemoteView::default();
        assert!(remote.placements.reserve(2, A, Block::Dirt, None, None));
        remote.placements.sync(&mut w);
        w.set(A[0], A[1], A[2], Block::Dirt);
        remote.placements.reconcile(&mut w, 2, &[None; 9]);
        assert_eq!(remote.placements.draw_only, [(A, Block::Dirt)]);
        assert!(remote.owner_reset(1));
        assert!(remote.placements.draw_only.is_empty());
        assert!(remote.placements.cubes.is_empty());
        w.set(A[0], A[1], A[2], Block::Air);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
    }

    #[test]
    fn placement_trace_uses_the_local_press_covered_by_the_reply() {
        use crate::connection::{Controls, Pace};
        let now = web_time::Instant::now();
        let mut pace = Pace::new(now);
        let mut controls = Controls::default();
        // Two neutral samples share a packet. A click gets the second packet.
        controls.push(Input::default());
        controls.push(Input::default());
        pace.sent(now, controls.sample(now, now).unwrap());
        controls.push(Input {
            edit: Some(Edit::Place(A)),
            command: Some(Command::Use),
            ..Input::default()
        });
        let press = Attempt {
            sequence: controls.sequence(),
            cell: A,
            block: Block::Dirt,
            support: None,
            cost: None,
        };
        let sample = controls.sample(now, now).unwrap();
        assert_eq!(sample.sequence, press.sequence);
        assert!(matches!(sample.input.edit, Some(Edit::Place(A))));
        pace.sent(now, sample);
        assert_eq!(pace.acknowledge_batch(now, None, 2).unwrap(), 0);
        assert_eq!(pace.acknowledged, 3);
        let receipt = rustcraft_net::EditReceipt {
            sequence: 2,
            cell: A,
            state: Block::Dirt.state_id(),
            tick: 108,
        };
        assert!(press.confirmed(pace.acknowledged, Some(receipt)));
        assert!(!press.confirmed(pace.acknowledged, None));
        assert!(!press.confirmed(
            pace.acknowledged,
            Some(rustcraft_net::EditReceipt { cell: B, ..receipt })
        ));
        assert!(!press.confirmed(
            pace.acknowledged,
            Some(rustcraft_net::EditReceipt {
                state: Block::Stone.state_id(),
                ..receipt
            })
        ));
        assert!(!press.confirmed(pace.acknowledged + 1, Some(receipt)));
    }

    #[test]
    fn a_receipt_cannot_put_back_a_block_removed_before_the_reply() {
        use rustcraft_net::Resolution;
        use rustcraft_voxel::player::support;
        let cell = [15, 100, -1];
        let feet = [15.5, 101., -0.5];
        for removed in [false, true] {
            let mut w = world();
            let mut remote = super::super::RemoteView::default();
            let mut actor = super::super::Explorer::default();
            let last = Stack::one(3);
            actor.pack.items.belt[0] = Some(last);
            w.set(15, 100, -1, Block::Stone);
            w.set(15, 100, -1, Block::Air);
            w.set(15, 100, 0, Block::Stone);
            assert!(remote.placements.reserve(
                2,
                cell,
                Block::Dirt,
                Some([15, 100, 0]),
                Some((0, last)),
            ));
            remote.placements.sync(&mut w);
            assert_eq!(support(&mut w, feet), Some(Block::Dirt));
            assert_eq!(
                remote.placements.belt(&actor.pack.items.belt).unwrap()[0],
                None
            );
            // The last item was spent in both cases. Air back to Air
            // produces no delta, but the placement still succeeded.
            actor.pack.items.belt[0] = None;
            if !removed {
                w.set(15, 100, -1, Block::Dirt);
            }
            let outcome = Resolution {
                through: 2,
                sampled_at: 2,
                epoch: 0,
            };
            remote.owner_step(outcome, &mut w, &actor);
            let p = &mut remote.placements;
            let expected = (!removed).then_some(Block::Dirt);
            assert_eq!(support(&mut w, feet), expected);
            assert!(p.belt(&actor.pack.items.belt).is_none());
            assert_eq!(actor.pack.items.belt[0], None);
            assert!(!p.retire(&mut w, |_| false));
            assert_eq!(p.cubes.len(), usize::from(!removed));
            assert!(!p.retire(&mut w, |_| true));
            assert!(p.cubes.is_empty());
            assert_eq!(support(&mut w, feet), expected);
            let mut body = rustcraft_voxel::player::Player::new(7);
            body.relocate(feet);
            for _ in 0..4 {
                body.step(&mut w, Default::default(), false, 0.05);
            }
            assert_eq!(body.grounded(), !removed);
            assert_eq!(body.feet[1] < feet[1], removed);
        }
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
        assert!(p.reconcile(&mut w, 1, &belt));
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert_eq!(w.loaded_block(B), Some(Block::Air));
        assert_eq!(w.loaded_block(other), Some(Block::Dirt));
        assert_eq!(p.belt(&belt).unwrap()[0].unwrap().count, 2);
        belt[0] = Some(Stack::one(1));
        assert!(p.reconcile(&mut w, 2, &belt));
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
        assert!(p.retire(&mut w, |_| false));
        assert!(p.cubes.is_empty());
        assert_eq!(w.loaded_block(B), Some(Block::Air));
    }

    #[test]
    fn mesh_publication_does_not_decide_whether_a_stride_survives() {
        use super::super::{Explorer, Player, movement::Motion};
        use rustcraft_net::TICK_DURATION;
        use web_time::Instant;

        // Confirm one cube, then change it halfway through an unsent step.
        // Both mesh schedules must replay the step against the new floor.
        for published in [true, false] {
            for (cell, next) in [
                ([10, 121, 12], Block::Air),
                ([8, 120, 12], Block::Stone),
                ([8, 120, 12], Block::Air),
            ] {
                let mut w = World::new(42);
                let mut p = Placements::default();
                let [x, y, z] = cell;
                w.set(8, 120, 12, Block::Stone);
                w.set(x, y, z, Block::Air);
                assert!(p.reserve(1, cell, Block::Dirt, None, None));
                p.sync(&mut w);
                w.set(x, y, z, Block::Dirt);
                assert!(!p.reconcile(&mut w, 1, &[None; 9]));
                assert!(!p.retire(&mut w, |_| published));
                assert_eq!(p.cubes.len(), usize::from(!published));

                let mut body = Player::new(42);
                body.relocate([8.5, 121., 12.5]);
                let actor = Explorer::default();
                Input::default().step_player(&mut w, &mut body, &actor);
                assert!(body.grounded());
                let mut motion = Motion::default();
                let start = Instant::now();
                motion.receive(start, 30, body, 0, &actor, &mut w);
                motion.sent_sample(start, Default::default(), &actor, &mut w);
                let step = Input {
                    movement: [0, 1],
                    ..Default::default()
                };
                let at = start + TICK_DURATION;
                motion.live(at, step, &actor, &mut w);
                let now = at + TICK_DURATION / 2;
                let before = motion.position(now).unwrap();
                assert!(before.z < body.feet[2]);

                w.set(x, y, z, next);
                if p.reconcile(&mut w, 2, &[None; 9]) {
                    motion.correct();
                }
                motion.receive(now, 31, body, 0, &actor, &mut w);
                assert_eq!(w.loaded_block(cell), Some(next));
                assert!(!p.retire(&mut w, |_| false));
                assert!(p.cubes.is_empty() && p.draw_only.is_empty());
                let after = motion.position(now).unwrap();
                assert_eq!(after.z, before.z, "{cell:?} {next:?} published={published}");
                step.step_player(&mut w, &mut body, &actor);
                assert_eq!(motion.predicted_feet(), Some(body.feet));
                assert_eq!(body.grounded(), y != 120 || next != Block::Air);
            }
        }
    }

    #[test]
    fn publication_can_take_longer_than_the_sound_window() {
        let mut w = world();
        let mut p = Placements::default();
        assert!(p.reserve(2, A, Block::Dirt, None, None));
        w.set(A[0], A[1], A[2], Block::Dirt);
        assert!(!p.reconcile(&mut w, 2, &[None; 9]));
        assert!(p.attempts.is_empty());
        assert!(!p.retire(&mut w, |_| false));
        assert_eq!(p.cubes, [(A, Block::Dirt)]);
        assert!(!p.reconcile(&mut w, 3, &[None; 9]));
        w.set(A[0], A[1], A[2], Block::Air);
        assert_eq!(w.loaded_block(A), Some(Block::Air));
        assert!(!p.reconcile(&mut w, 4, &[None; 9]));
        assert!(p.cubes.is_empty());
        assert!(!p.retire(&mut w, |_| false));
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
        remote.owner_step(tick.effects.owner_resolution, slot.world, slot.explorer);
        assert!(remote.placements.attempts.is_empty());
        assert_eq!(remote.placements.draw_only, [(destination, Block::Dirt)]);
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
