use super::*;

impl Life {
    // The magazine already spent one item. Return false on any failure
    // so the normal outlet ejects that exact stack once.
    pub(super) fn dispense_vehicle(
        &mut self,
        w: &mut World,
        outlet: Cell,
        direction: Cell,
        stack: Stack,
    ) -> bool {
        let Some(kind) = VehicleKind::from_item(stack.id) else {
            return false;
        };
        if kind == VehicleKind::CommandCart
            || direction == [0; 3]
            || stack.meta != 0
            || !stack.valid()
        {
            return false;
        }
        // Only air lets the dispenser look one cell lower for rails or water.
        let mut target = outlet;
        if at(w, outlet).is_air() {
            target[1] -= 1;
        }
        let ticket = if kind.boat() {
            self.fleet.dispense_boat(w, kind, target, direction)
        } else {
            self.fleet
                .launch(w, kind, target, direction.map(|d| d as f32))
        };
        if ticket.is_none() {
            return false;
        }
        self.machines.vibrate(w, target, self.time, 14, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    const OUTLET: Cell = [8, 116, 8];
    const SOURCE: Cell = [7, 116, 8];
    const SWITCH: Cell = [7, 117, 8];
    const EAST: Point = [1., 0., 0.];

    fn rig(front: Block, below: Block, machine: Block) -> (Life, World) {
        let (mut life, mut world) = (Life::default(), World::with_generator(11, Generator::End));
        world.set(8, 114, 8, Block::Stone);
        world.set(8, 115, 8, below);
        world.set(8, 116, 8, front);
        world.set(9, 115, 8, Block::Stone);
        world.set(9, 116, 8, Block::Stone);
        for (p, b) in [(SOURCE, machine), (SWITCH, Block::Lever)] {
            assert!(life.change(&mut world, p, b));
            life.machines.edit(&mut world, p, EAST, [0, -1, 0]);
        }
        (life, world)
    }

    fn fire(life: &mut Life, world: &mut World, stack: Stack) -> Vec<Stack> {
        if at(world, SOURCE).launch_id() == 23 {
            assert!(
                life.machines
                    .load_dispenser(world, SOURCE, stack.id, stack.meta, 1)
            );
        } else {
            life.automation.get_mut(&SOURCE).unwrap().slots[0] = Some(stack);
        }
        assert!(life.machines.interact(world, SWITCH, life.time));
        for _ in 0..5 {
            life.time += 1;
            life.step_machines(world, &[]);
        }
        assert!(life.machines.dispenser_stacks(SOURCE).next().is_none());
        if let Some(machine) = life.automation.get(&SOURCE) {
            assert!(machine.slots.iter().all(Option::is_none));
        }
        life.entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect()
    }

    fn canal(front: Block, below: Block, machine: Block) -> (Life, World) {
        let (life, mut world) = rig(front, below, machine);
        // Clear the far side of the bow, beyond the outlet cell.
        world.set(9, 115, 8, below);
        world.set(9, 116, 8, front);
        (life, world)
    }

    #[test]
    fn all_boats_and_rafts_launch_over_water_with_their_original_hold_and_heading() {
        for id in std::iter::once(333).chain(621..=641) {
            for (front, below, level) in [
                (Block::Water, Block::Stone, 116),
                (Block::Air, Block::Water, 115),
            ] {
                let (mut life, mut world) = canal(front, below, Block::Dispenser);
                let drops = fire(&mut life, &mut world, Stack::one(id));
                assert!(drops.is_empty(), "{id} {front:?} {drops:?}");
                let restored: Life =
                    serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                let mut craft = restored.fleet.views();
                let v = craft.next().unwrap();
                assert!(craft.next().is_none());
                assert_eq!(v.kind.item(), id);
                assert_eq!(cell(v.at), [8, level, 8]);
                assert_eq!([v.at[0], v.at[2]], [8.75, 8.5]);
                assert_eq!(v.yaw, std::f32::consts::FRAC_PI_2);
                let slots = restored.fleet.vehicle_chest_slots(v.id);
                assert_eq!(
                    slots.as_deref().map(<[_]>::len),
                    (621..=631).contains(&id).then_some(27)
                );
                assert_eq!(world.get(8, level, 8), Block::Water);
            }
        }
    }

    #[test]
    fn only_a_free_water_launch_spends_the_hull_without_ejecting_it() {
        let dropper = Block::Dropper.automation_pose([1, 0, 0], [0, 1, 0], false, false);
        let stack = Stack::one(631);
        for (front, below, device) in [
            (Block::Water, Block::Stone, dropper),
            (Block::PackedIce, Block::Water, Block::Dispenser),
            (Block::Air, Block::Air, Block::Dispenser),
            (Block::Stone, Block::Water, Block::Dispenser),
        ] {
            let (mut life, mut world) = canal(front, below, device);
            assert_eq!(fire(&mut life, &mut world, stack), [stack]);
            assert!(life.fleet.views().next().is_none());
        }
        let (mut life, mut world) = canal(Block::Water, Block::Stone, Block::Dispenser);
        world.set(9, 117, 8, Block::Stone);
        assert_eq!(fire(&mut life, &mut world, stack), [stack]);
        assert!(life.fleet.views().next().is_none());
        let (mut life, mut world) = canal(Block::Water, Block::Stone, Block::Dispenser);
        let existing = life
            .fleet
            .launch(&mut world, VehicleKind::Boat, OUTLET, EAST)
            .unwrap();
        assert_eq!(fire(&mut life, &mut world, stack), [stack]);
        assert!(life.fleet.views().map(|v| v.id).eq([existing]));
    }

    #[test]
    fn a_dispenser_cannot_authorize_a_command_cart() {
        let (mut life, mut world) = rig(Block::RailEastWest, Block::Stone, Block::Dispenser);
        let stack = Stack::one(836);
        assert_eq!(fire(&mut life, &mut world, stack), [stack]);
        assert!(life.fleet.views().next().is_none());
    }

    #[test]
    fn every_cart_dispenses_onto_track_in_front_or_below_air() {
        for id in [328, 342, 343, 407, 408] {
            for (front, below, height) in [
                (Block::RailEastWest, Block::Stone, 116.14),
                (Block::WetPoweredRailEastWest, Block::Stone, 116.14),
                (Block::Air, Block::DetectorRailEastWest, 115.14),
                (Block::RailUpEast, Block::Stone, 116.64),
                (Block::Air, Block::ActivatorRailEastWest, 115.14),
                (Block::Air, Block::RailUpEast, 115.64),
            ] {
                let (mut life, mut world) = rig(front, below, Block::Dispenser);
                let drops = fire(&mut life, &mut world, Stack::one(id));
                assert!(drops.is_empty(), "{id} {front:?} {below:?} {drops:?}");
                let mut carts = life.fleet.views();
                let cart = carts.next().unwrap();
                assert_eq!(cart.kind.item(), id);
                assert_eq!(cart.at, [8.5, height, 8.5]);
                assert!(carts.next().is_none());
            }
        }
    }

    #[test]
    fn downward_dispenser_reaches_a_rail_but_never_skips_two_air_cells() {
        for gap in 0..=2 {
            let (mut life, mut world) = rig(Block::Air, Block::Air, Block::Dispenser);
            life.machines
                .edit(&mut world, SOURCE, [0., -1., 0.], [0, -1, 0]);
            world.set(7, 114 - gap, 8, Block::Stone);
            world.set(7, 115 - gap, 8, Block::RailNorthSouth);
            let stack = Stack::one(342);
            let drops = fire(&mut life, &mut world, stack);
            if gap == 2 {
                assert_eq!(drops, [stack]);
                assert!(life.fleet.views().next().is_none());
            } else {
                assert!(drops.is_empty());
                let cart = life.fleet.views().next().unwrap();
                assert_eq!(cell(cart.at), [7, 115 - gap, 8]);
                assert_eq!(cart.kind, VehicleKind::ChestCart);
            }
        }
    }

    #[test]
    fn occupied_blocked_or_unsuitable_outlets_leave_one_unchanged_item() {
        let cart = Stack::one(407);
        for (front, below, stack) in [
            (Block::Air, Block::Stone, cart),
            (Block::Stone, Block::RailEastWest, cart),
            (Block::Water, Block::RailEastWest, cart),
            (Block::RailEastWest, Block::Stone, Stack::one(333)),
            (
                Block::RailEastWest,
                Block::Stone,
                Stack {
                    meta: 73,
                    ..Stack::one(328)
                },
            ),
        ] {
            let (mut life, mut world) = rig(front, below, Block::Dispenser);
            assert_eq!(fire(&mut life, &mut world, stack), [stack]);
            assert!(life.fleet.views().next().is_none());
        }
        let (mut life, mut world) = rig(Block::RailEastWest, Block::Stone, Block::Dispenser);
        let id = life
            .fleet
            .launch(&mut world, VehicleKind::Cart, OUTLET, EAST)
            .unwrap();
        assert_eq!(fire(&mut life, &mut world, cart), [cart]);
        assert_eq!(life.fleet.views().map(|v| v.id).collect::<Vec<_>>(), [id]);
    }

    #[test]
    fn dropper_always_ejects_a_cart_item_even_over_open_track() {
        let dropper = Block::Dropper.automation_pose([1, 0, 0], [0, 1, 0], false, false);
        let (mut life, mut world) = rig(Block::RailEastWest, Block::Stone, dropper);
        let stack = Stack::one(407);
        assert_eq!(fire(&mut life, &mut world, stack), [stack]);
        assert!(life.fleet.views().next().is_none());
    }
}
