use super::Tier;
use crate::life::offhand::LEFT;

// Draws share the existing 1–21 scale with bows. Keep shield poses intact.
pub const FIRST_TIRED: u8 = super::super::LAST_GUARD_POSE + 1;
pub const LAST_TIRED: u8 = FIRST_TIRED + 7;
pub const DISENGAGED: u8 = LAST_TIRED + 1;
pub const EXPIRED: u8 = DISENGAGED + 1;

pub fn hand_pose(pose: u8) -> u8 {
    pose & !LEFT
}

impl Tier {
    pub(in crate::life::combat) fn pose(self, elapsed: u64) -> u8 {
        let delay = u64::from(self.delay);
        let age = elapsed.saturating_sub(delay);
        if elapsed < delay {
            1 + (elapsed * 20 / delay) as u8
        } else if age <= u64::from(self.unseat_until) {
            21
        } else if age <= u64::from(self.push_until) {
            FIRST_TIRED + ((age - u64::from(self.unseat_until) - 1) % 8) as u8
        } else if age <= u64::from(self.damage_until) {
            DISENGAGED
        } else {
            EXPIRED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::{Explorer, combat::spear::profile};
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
                    hand: if offhand {
                        crate::life::Hand::Off
                    } else {
                        crate::life::Hand::Main
                    },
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
                    let left = a.offhand_view().unwrap();
                    assert!(left.valid());
                    assert_eq!(left.pose, offhand.then_some(expected));
                }
                a.gear.offhand = Some(Stack::one(1));
                a.sync_weapon(100, 0);
                assert_eq!(a.offhand_view().unwrap().pose, None);
            }
        }
    }
}
