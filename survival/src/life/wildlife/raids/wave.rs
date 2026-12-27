use super::*;
use Creature::*;

pub(super) fn eligible(e: &Entity) -> bool {
    e.health > 0 && raider(e)
}

pub(super) fn raider(e: &Entity) -> bool {
    matches!(
        e.body,
        Body::Creature(Pillager | Vindicator | Evoker | Witch | Ravager | Illusioner)
    )
}

fn extra(difficulty: Difficulty, roll: u64) -> usize {
    match difficulty {
        Difficulty::Peaceful => 0,
        Difficulty::Easy => usize::from(roll.is_multiple_of(4)),
        Difficulty::Normal => (roll & 1) as usize,
        Difficulty::Hard => (roll % 3) as usize,
    }
}

impl Raid {
    // Bonus waves repeat the final regular formation. Extra guards and
    // specialists are independent draws at the current difficulty.
    fn roster(&self, difficulty: Difficulty, seed: u64) -> Vec<(Creature, Option<Creature>)> {
        let next = self.wave + 1;
        let bonus = next > self.groups;
        let (bows, axes, casters, witches, beasts) = match next.min(self.groups) {
            1 => (4, 0, 0, 0, 0),
            2 => (3, 2, 0, 0, 0),
            3 => (3, 0, 0, 0, 1),
            4 => (4, 1, 0, 3, 0),
            5 => (4, 4, 1, 0, 1),
            6 => (4, 2, 1, 0, 0),
            7 => (2, 5, 2, 1, 2),
            _ => unreachable!(),
        };
        let reinforced = difficulty != Difficulty::Easy;
        let support = next > 2 && next != 4 && reinforced && mix(seed ^ 0x74) & 1 == 0;
        let charge = bonus && reinforced && mix(seed ^ 0x75) & 1 == 0;
        [
            (Ravager, beasts + usize::from(charge)),
            (Vindicator, axes + extra(difficulty, mix(seed ^ 0x76))),
            (Pillager, bows + extra(difficulty, mix(seed ^ 0x77))),
            (Evoker, casters),
            (Witch, witches + usize::from(support)),
        ]
        .into_iter()
        .flat_map(|(kind, n)| {
            // A bonus repeats the ground roster, but seats use the
            // absolute wave number. The sixth wave has no passengers.
            (0..n).map(move |i| {
                let rider = match (kind, next, i) {
                    (Ravager, 5, _) => Some(Pillager),
                    (Ravager, 7.., 0) => Some(Evoker),
                    (Ravager, 7.., _) => Some(Vindicator),
                    _ => None,
                };
                (kind, rider)
            })
        })
        .collect()
    }

    fn enlist(&mut self, life: &mut Life, mob: Mob, leader: bool) -> u64 {
        life.spawn_creature(mob.at, mob.kind);
        let e = life.entities.last_mut().unwrap();
        if leader {
            e.fleece = (e.fleece & !15) | 1;
        }
        self.members.insert(e.id);
        self.total_health += u32::from(e.health);
        life.wild_since.insert(e.id, life.time);
        e.id
    }

    pub(super) fn deploy(
        &mut self,
        life: &mut Life,
        w: &mut World,
        village: &Village,
        observers: &[Observer],
        seed: u64,
    ) -> bool {
        let roster = self.roster(life.rules.difficulty, seed);
        let seats = roster.iter().filter(|(_, rider)| rider.is_some()).count();
        if life.entities.len() + roster.len() + seats > 256 {
            return false;
        }
        let Some(site) = self.landing(w, village, seed) else {
            return false;
        };
        let Some(formation) = sites::formation(life, w, site, observers, &roster) else {
            return false;
        };

        self.total_health = 0;
        let mut led = false;
        for (mob, passenger) in formation {
            let leader = !led && matches!(mob.kind, Vindicator | Pillager);
            let mount = self.enlist(life, mob, leader);
            led |= leader;
            if let Some(passenger) = passenger {
                let rider = self.enlist(life, passenger, false);
                life.jockeys.push(Jockey { mount, rider });
            }
        }
        self.wave += 1;
        true
    }
}

#[test]
fn special_actors_do_not_spawn_as_raiders_or_passengers() {
    for (difficulty, groups) in [
        (Difficulty::Easy, 3),
        (Difficulty::Normal, 5),
        (Difficulty::Hard, 7),
    ] {
        for wave in 0..=groups {
            let raid = Raid {
                groups,
                wave,
                ..Raid::default()
            };
            for seed in 0..64 {
                let roster = raid.roster(difficulty, seed);
                assert!(roster.iter().any(|&(k, _)| k == Pillager));
                for (base, rider) in roster {
                    assert!(!matches!(base, Giant | Illusioner));
                    assert!(!matches!(rider, Some(Giant | Illusioner)));
                }
            }
        }
    }
}
