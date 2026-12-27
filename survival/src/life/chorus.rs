use super::{Block, Explorer, Life, Point, World};
use crate::environment::mix;
use rustcraft_voxel::player::standing_on;

impl Life {
    pub(super) fn chorus_destination(
        &self,
        w: &mut World,
        feet: Point,
        owner: u64,
    ) -> Option<Point> {
        let mut destination = None;
        let mut seed = mix(w.seed() ^ self.time.rotate_left(33) ^ owner.rotate_left(19));
        let mut offset = || {
            seed = mix(seed.wrapping_add(1));
            (seed >> 40) as f32 / 1_048_576. - 8.
        };
        for _ in 0..16 {
            let x = (feet[0] + offset()).floor() as i32;
            let y = (feet[1] + offset()).floor() as i32;
            let z = (feet[2] + offset()).floor() as i32;
            if let Some(dest) = landing(w, x, y, z)
                && (dest[0] - feet[0]).abs() <= 8.
                && (dest[2] - feet[2]).abs() <= 8.
                && dest != feet
            {
                destination = Some(dest);
                break;
            }
        }
        destination
    }

    pub(super) fn finish_chorus(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        feet: Point,
    ) -> Option<Point> {
        if !a.fruit_cooldown.start() {
            return None;
        }
        let mut destination = self.chorus_destination(w, feet, a.owner);
        if let Some(ride) = a.mount {
            // A seat may fit beneath a roof too low for a standing rider.
            // With no safe exit, keep the ticket but still spend the fruit.
            if destination.is_none() && w.loaded_block(super::cell(feet)).is_some() {
                let exit = rustcraft_voxel::player::Player::ejection_landing(feet, w)?;
                destination = (exit != feet).then_some(exit);
            }
            self.release_ride(ride, a.owner);
            a.mount = None;
            a.pig_peak = None;
        }
        if destination.is_some() {
            a.reset_fall();
        }
        destination
    }
}

// Walk down to the first support. A blocked landing must reject this
// attempt rather than tunnelling through its floor to another room.
fn landing(w: &mut World, x: i32, y: i32, z: i32) -> Option<Point> {
    let ceiling = y.clamp(w.min_y(), w.max_y());
    for h in (w.min_y()..ceiling).rev() {
        let floor = [x, h, z];
        let support = w.loaded_block(floor)?;
        if !support.is_solid() {
            continue;
        }
        let feet = standing_on(w, floor)?;
        for level in h..=(feet[1] + 1.8).floor() as i32 {
            let block = w.loaded_block([x, level, z])?;
            if matches!(block, Block::PowderSnow | Block::WitherRose)
                || block.campfire_lit()
                || block.is_waterlogged()
                || block.sweet_berry_age().is_some_and(|age| age > 0)
            {
                return None;
            }
        }
        return Some(feet);
    }
    None
}

#[test]
fn landing_rejects_obstructions_hazards_fluids_and_unloaded_columns() {
    use rustcraft_voxel::Generator;
    let mut w = World::with_generator(104, Generator::Void);
    assert_eq!(landing(&mut w, 100, 70, 100), None);
    assert!(w.loaded_block([100, 63, 100]).is_none());
    w.set(100, 63, 100, Block::Stone);
    assert_eq!(landing(&mut w, 100, 70, 100), Some([100.5, 64., 100.5]));
    for (y, b) in [
        (64, Block::Water),
        (65, Block::Stone),
        (64, Block::WitherRose),
        (63, Block::MagmaBlock),
        (63, Block::Campfire),
        (64, Block::PowderSnow),
    ] {
        w.set(100, y, 100, b);
        assert_eq!(landing(&mut w, 100, 64, 100), None, "{b:?}");
        w.set(100, y, 100, if y == 63 { Block::Stone } else { Block::Air });
    }
}

#[test]
fn a_fruit_attempt_releases_the_mount_even_if_no_landing_is_loaded() {
    let mut w = World::new(23);
    let mut l = Life::default();
    let mut a = Explorer {
        owner: 42,
        mount: Some(super::Ride::Pig(5)),
        pig_peak: Some(124.),
        ..Default::default()
    };
    l.saddles.insert(5, Some((a.owner, l.time)));
    assert_eq!(l.finish_chorus(&mut w, &mut a, [1024.5, 89., 1024.5]), None);
    assert!(a.mount.is_none());
    assert!(l.saddles[&5].is_none());
    assert_eq!(a.pig_peak, None);
}

#[test]
fn a_failed_fruit_cannot_leave_a_cart_rider_inside_a_tunnel_roof() {
    use super::{Aim, Command, Ride, Stack};
    use rustcraft_voxel::{Generator, player::Player, vehicles::VehicleKind};
    let mut w = World::with_generator(23, Generator::Void);
    w.set(100, 114, 100, Block::Stone);
    w.set(100, 115, 100, Block::Rail);
    w.set(100, 117, 100, Block::Stone);
    w.set(101, 114, 100, Block::Stone);
    let mut life = Life::default();
    let id = life
        .fleet
        .launch(&mut w, VehicleKind::Cart, [100, 115, 100], [0., 0., -1.])
        .unwrap();
    let ticket = life.fleet.board_cart(&mut w, id, 0).unwrap();
    let feet = life.fleet.rider_position(ticket).unwrap();
    let mut a = Explorer {
        owner: 42,
        mount: Some(Ride::Craft(ticket)),
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(650)
    });
    let aim = Aim {
        feet,
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    life.act(&mut w, &mut a, aim, false, Some(Command::Eat));
    life.time = 32;
    // If every possible exit is hazardous the original ticket must stay valid.
    w.set(100, 114, 100, Block::MagmaBlock);
    w.set(101, 114, 100, Block::Air);
    let mut sealed = life.clone();
    let mut rider = a.clone();
    assert_eq!(sealed.finish_chorus(&mut w, &mut rider, feet), None);
    assert_eq!(rider.craft_ticket(), Some(ticket));
    assert_eq!(sealed.fleet.rider_position(ticket), Some(feet));
    assert!(!rider.fruit_cooldown.ready());
    w.set(100, 114, 100, Block::Stone);
    w.set(101, 114, 100, Block::Stone);
    let result = life.act(&mut w, &mut a, aim, false, Some(Command::EndMeal));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(650)));
    assert!(!a.fruit_cooldown.ready());
    assert!(a.mount.is_none());
    assert!(life.fleet.rider_position(ticket).is_none());
    let mut player = Player::new(23);
    player.feet = result.teleport.unwrap_or(feet);
    assert!(!player.obstructed_by_edit(&w), "{:?}", player.feet);
    assert!(!player.recover_ejection(&mut w));
}
