use super::*;
use Creature::{Piglin, PiglinBrute};
use Weapon::{Crossbow, GoldenAxe, GoldenSword};
use structures::BastionPool;

#[cfg(test)]
mod tests;

// The dedicated axe guard is a separate connector. Only the other
// entries in the melee pool compete for the mixed melee position.
fn guard(pool: BastionPool, draw: u64) -> Option<(Creature, Weapon)> {
    Some(match pool {
        BastionPool::Brute => (PiglinBrute, GoldenAxe),
        BastionPool::Melee if draw % 6 < 5 => (PiglinBrute, GoldenAxe),
        BastionPool::Melee => (Piglin, GoldenSword),
        BastionPool::General => match draw % 10 {
            0 => (PiglinBrute, GoldenAxe),
            1..=4 => (Piglin, GoldenSword),
            5..=8 => (Piglin, Crossbow),
            _ => return None,
        },
    })
}

fn supported(pool: BastionPool, floor: Option<Block>) -> bool {
    match pool {
        BastionPool::Brute => floor == Some(Block::Blackstone),
        BastionPool::Melee => floor == Some(Block::PolishedBlackstoneBricks),
        // The recessed posts settle one block lower. Some overlook lava.
        BastionPool::General => {
            matches!(floor, Some(Block::Basalt | Block::PolishedBlackstoneBricks))
        }
    }
}

impl Life {
    pub(in crate::life::wildlife) fn bastion_residents(
        &mut self,
        w: &World,
        feet: Point,
        players: &[Point],
    ) {
        let [x, _, z] = cell(feet);
        for (marker, pool) in structures::bastion_posts(w.generator(), w.seed(), [x, z]) {
            if self.sentries.occupied.contains(&marker)
                || dist(base(marker), feet) > ACTIVE_RADIUS * ACTIVE_RADIUS
                || w.loaded_block(marker).is_none()
            {
                continue;
            }

            // Resolve once per post, independent of who approaches first.
            let [x, y, z] = marker;
            let horizontal = (u64::from(x as u32) << 32) | u64::from(z as u32);
            let seed =
                mix(w.seed() ^ 0x0062_6173_7469_6f6e ^ mix(horizontal) ^ u64::from(y as u32));
            // Peaceful spends a brute's post but still admits an ordinary piglin.
            let Some((kind, hand)) = guard(pool, mix(seed ^ 0x9e37)).filter(|(kind, _)| {
                self.rules.difficulty != Difficulty::Peaceful || kind.allowed_in_peaceful()
            }) else {
                self.sentries.occupied.insert(marker);
                continue;
            };
            let mob = Mob::unowned(kind, base(marker), false);
            if !self.may_spawn(kind)
                || !supported(pool, w.loaded_block([x, y - 1, z]))
                || w.loaded_block(marker) != Some(Block::Air)
                || w.loaded_block([x, y + 1, z]) != Some(Block::Air)
                || !self.room_for(mob)
                || !self.clear_of_travelers(w, mob, players)
            {
                continue;
            }
            self.spawn_creature(mob.at, kind);
            let e = self.entities.last_mut().unwrap();
            e.kit = loadout::piglin_kit(seed, hand);
            self.recovery
                .enchant_spawn(e, kind, seed, self.rules.difficulty, self.time);
            self.sentries.residents.insert(e.id);
            self.sentries.occupied.insert(marker);
        }
    }
}
