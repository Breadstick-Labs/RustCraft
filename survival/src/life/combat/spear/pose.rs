use super::{Explorer, Tier, profile};

// Draws share the existing 1–21 scale with bows. Keep shield poses intact.
pub const FIRST_TIRED: u8 = super::super::LAST_GUARD_POSE + 1;
pub const LAST_TIRED: u8 = FIRST_TIRED + 7;
pub const DISENGAGED: u8 = LAST_TIRED + 1;
pub const EXPIRED: u8 = DISENGAGED + 1;
// Only the owner receives this flag. Peer views split the two hands.
const LEFT: u8 = 0x80;

pub fn hand_pose(pose: u8) -> u8 {
    pose & !LEFT
}

impl Tier {
    pub(in crate::life::combat) fn pose(self, elapsed: u64, left: bool) -> u8 {
        let delay = u64::from(self.delay);
        let age = elapsed.saturating_sub(delay);
        let value = if elapsed < delay {
            1 + (elapsed * 20 / delay) as u8
        } else if age <= u64::from(self.unseat_until) {
            21
        } else if age <= u64::from(self.push_until) {
            FIRST_TIRED + ((age - u64::from(self.unseat_until) - 1) % 8) as u8
        } else if age <= u64::from(self.damage_until) {
            DISENGAGED
        } else {
            EXPIRED
        };
        if left { LEFT | value } else { value }
    }
}

/// Only the visible material and animation are public. Do not transmit
/// enchantments, durability, slot indexes or unrelated offhand items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OffhandSpear {
    pub item: u16,
    pub pose: Option<u8>,
}

impl OffhandSpear {
    pub fn valid(self) -> bool {
        profile(self.item).is_some()
            && matches!(self.pose, None | Some(1..=21 | FIRST_TIRED..=EXPIRED))
    }
}

impl Explorer {
    pub fn main_pose(&self) -> Option<u8> {
        self.weapon_pose.filter(|pose| pose & LEFT == 0)
    }

    pub fn offhand_spear(&self) -> Option<OffhandSpear> {
        let item = self.gear.offhand?.id;
        profile(item)?;
        Some(OffhandSpear {
            item,
            pose: self
                .weapon_pose
                .filter(|pose| pose & LEFT != 0)
                .map(hand_pose),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stack, life::combat::WeaponUse};

    #[test]
    fn spear_pose_follows_the_contact_windows_and_only_the_active_hand() {
        for item in 533..=539 {
            let t = profile(item).unwrap();
            let start = 60 + u64::from(t.delay);
            let unseat = start + u64::from(t.unseat_until);
            let push = start + u64::from(t.push_until);
            let damage = start + u64::from(t.damage_until);
            for offhand in [false, true] {
                let mut a = Explorer::default();
                a.gear.offhand = Some(Stack::one(item));
                a.weapon = Some(WeaponUse {
                    offhand,
                    item,
                    slot: 0,
                    since: 60,
                });
                for (tick, expected) in [
                    (60, 1),
                    (start, 21),
                    (unseat, 21),
                    (unseat + 1, FIRST_TIRED),
                    (unseat + 8, LAST_TIRED),
                    (unseat + 9, FIRST_TIRED),
                    (push + 1, DISENGAGED),
                    (damage, DISENGAGED),
                    (damage + 1, EXPIRED),
                    (u64::MAX, EXPIRED),
                ] {
                    a.weapon_pose = a.weapon_progress(tick);
                    assert_eq!(a.main_pose(), (!offhand).then_some(expected));
                    let left = a.offhand_spear().unwrap();
                    assert!(left.valid());
                    assert_eq!(left.pose, offhand.then_some(expected));
                }
                a.gear.offhand = Some(Stack::one(1));
                assert!(a.offhand_spear().is_none());
            }
        }
    }
}
