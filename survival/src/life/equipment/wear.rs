//! Armor rolls Unbreaking per durability point. The ordinary hit can
//! affect all four slots, with a separate helmet cost for falling objects.
use super::{Explorer, Stack};
use crate::{environment::mix, wear_tool};

impl Explorer {
    pub(in crate::life) fn armor_seed(&self) -> u64 {
        // Both inputs persist through a checkpoint. No new random state.
        mix(self.journal.ticks ^ self.owner.rotate_left(13))
    }

    pub(in crate::life) fn wear_helmet(&mut self, impact: u8) {
        let seed = self.armor_seed();
        let points = u16::from((impact / 4).max(1));
        damage(&mut self.gear.armor[0], points, seed, 4);
    }
}

/// Three times in five, armor always wears. For the remaining two, use the
/// ordinary 1/(level+1) chance. Keep both draws identical for Soul Speed.
pub(in crate::life) fn spends(level: u8, draw: u64) -> bool {
    level == 0
        || mix(draw ^ 0x50e1) % 5 < 3
        || mix(draw ^ 0x7a69).is_multiple_of(1 + u64::from(level))
}

pub(super) fn damage(piece: &mut Option<Stack>, points: u16, seed: u64, slot: usize) {
    let mut wear = points;
    let level = piece.map_or(0, |s| s.spells().level(34));
    if level > 0 {
        // Reserve the low 16 bits for points within a single slot.
        let draw = seed ^ ((slot as u64) << 16);
        for point in 0..points {
            if !spends(level, draw ^ u64::from(point)) {
                wear -= 1;
            }
        }
    }
    wear_tool(piece, wear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_saves_the_rank_specific_share_without_changing_soul_speed() {
        for (level, expected) in [(0, 0.), (1, 0.2), (2, 4. / 15.), (3, 0.3)] {
            let mut saved = 0;
            for draw in 0..20_000 {
                let prior = mix(draw ^ 0x50e1) % 5 < 3
                    || mix(draw ^ 0x7a69).is_multiple_of(1 + u64::from(level));
                assert_eq!(spends(level, draw), prior);
                saved += i32::from(!prior);
            }
            assert!((f64::from(saved) / 20_000. - expected).abs() < 0.01);
        }
    }

    #[test]
    fn armor_unbreaking_rolls_each_point_and_replays_across_a_save() {
        let mut actor = Explorer::default();
        actor.gear.armor = [668, 669, 670, 671].map(|id| {
            let mut piece = Stack::one(id);
            let mut spells = piece.spells();
            spells.add(34, 3);
            piece.enchant(spells);
            assert!(piece.valid());
            Some(piece)
        });
        actor.journal.ticks = 127;
        actor.hurt(4, 0, true);
        let save = serde_json::to_vec(&actor).unwrap();
        let mut loaded: Explorer = serde_json::from_slice(&save).unwrap();
        let mut partial = [false; 4];
        let mut independent = false;
        let mut helmet_costs = [false; 3];
        for _ in 0..64 {
            let before = actor.gear.armor.map(|s| s.unwrap().damage());
            for a in [&mut actor, &mut loaded] {
                a.journal.ticks += 20;
                a.vitals = Default::default();
                a.hurt(8, 0, true);
                let armor = a.gear.armor;
                a.hurt(8, 0, true);
                assert_eq!(a.gear.armor, armor);
                let after = armor.map(|s| s.unwrap().damage());
                for i in 0..4 {
                    partial[i] |= after[i] - before[i] == 1;
                }
                independent |= after[1] - before[1] != after[2] - before[2];
                a.wear_helmet(8);
                let extra = a.gear.armor[0].unwrap().damage() - after[0];
                helmet_costs[usize::from(extra)] = true;
            }
            assert_eq!(actor.gear.armor, loaded.gear.armor);
            assert_eq!(actor.vitals.health, loaded.vitals.health);
        }
        assert!(independent && partial.into_iter().all(|done| done));
        assert_eq!(helmet_costs, [true; 3]);
    }
}
