//! Sunlight checks for exposed undead. Use the simulation clock for the
//! independent draws so that skipping a night never replays a wear sequence.
use super::*;

pub(super) fn chance(time: u64) -> u64 {
    // The exposed sky loses one light level at a time through twilight.
    // A level of 11 or below is too dark. Express (brightness - .4) / 15
    // as tickets per million for levels 15, 14, 13 and 12 respectively.
    match time % DAY {
        0..=12030 | 23970.. => 40000,
        12031..=12194 | 23806..=23969 => 25185,
        12195..=12358 | 23642..=23805 => 14603,
        12359..=12522 | 23478..=23641 => 6667,
        _ => 0,
    }
}

impl Mob {
    pub(super) fn sun_check(self, w: &mut World, now: u64, chance: u64) -> bool {
        use Creature::*;
        if chance == 0
            || !matches!(
                self.kind,
                Skeleton
                    | Stray
                    | Bogged
                    | Zombie
                    | Drowned
                    | Frostbite
                    | Phantom
                    | ZombieHorse
                    | ZombieNautilus
                    | WitherSkeleton
            )
            || mix(now ^ self.id.rotate_left(29) ^ 0x5ea1) % 1_000_000 >= chance
        {
            return false;
        }
        let body =
            rustcraft_voxel::player::body_contact(self.at, self.radius(), self.height(), |p| {
                w.loaded_block(p).unwrap_or(Block::Air)
            });
        if body.water || body.powder_snow.is_some() {
            return false;
        }
        let mut eye = cell(self.at);
        eye[1] = (self.at[1] + self.eye_height()).floor() as i32;
        crate::environment::upper_blocks(w, eye)
            .all(|(_, b)| rustcraft_voxel::lighting::opacity(b) == 0 || b == Block::Ice)
    }
}

/// The kit carries only the visible material over the network. Store damage
/// on the host and update the kit on the breaking tick, which is still shaded.
pub(super) fn helmet(
    e: &mut Entity,
    wear: &mut std::collections::BTreeMap<u64, u16>,
    damage: bool,
) -> bool {
    use ArmorMaterial::*;
    let limit = match e.kit.armor(0) {
        None => return false,
        Leather => 55,
        Gold => 77,
        Copper => 121,
        Iron | Chain => 165,
        Diamond => 363,
        Netherite => 407,
    };
    if damage {
        let n = wear.entry(e.id).or_default();
        *n = n.saturating_add(1);
        if *n >= limit {
            e.kit = e.kit.with_armor(0, None);
            wear.remove(&e.id);
        }
    }
    true
}
