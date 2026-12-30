//! Only active adult sniffers keep search time and previous dig sites.
use super::*;
use crate::orchard::{PITCHER_POD, TORCHFLOWER_SEEDS};

const COOLDOWN: u16 = 8 * 60 * 20;
const DIG_TICKS: u8 = 40;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Digging {
    wait: u16,
    progress: u8,
    origin: Point,
    recent: Vec<Cell>,
}

fn site(w: &mut World, me: Mob, head: Point) -> Option<Cell> {
    use Block::*;
    let p = cell(above(head, -0.01));
    let ground = w.loaded_block(p)?;
    if !(matches!(
        ground,
        Dirt | Grass | CoarseDirt | RootedDirt | Podzol | MossBlock | PaleMossBlock | Mud
    ) || ground.root_axis().is_some())
        || terrain::surface_contact_read(
            w,
            me.at,
            me.radius(),
            me.at[1] - 0.3,
            me.at[1] + 0.001,
            terrain::TerrainRead::Loaded,
        )?
        .0 != me.at[1]
        || !terrain::loaded_line(w, above(me.at, 0.5), above(head, 0.2))
        || w.loaded_block(cell(head))?.is_fluid()
        || rustcraft_voxel::player::body_contact(me.at, me.radius(), me.height(), |q| {
            w.loaded_block(q).unwrap_or(Water)
        })
        .water
    {
        return None;
    }
    Some(p)
}

impl Brain {
    pub(super) fn sniff(&mut self, w: &mut World, s: &Senses, actions: &mut Vec<Action>) {
        let dig = self.digging.get_or_insert_with(|| {
            Box::new(Digging {
                wait: 100 + (s.draw(w) % 100) as u16,
                progress: 0,
                origin: s.me.at,
                recent: Vec::new(),
            })
        });
        if dig.wait > 0 {
            dig.wait -= 1;
            return;
        }

        // Keep facing the chosen patch while working. Normal goals such
        // as following food or escaping danger take precedence every tick.
        let digging = self.plan.goal == Goal::Forage;
        let [x, y, z] = s.me.at;
        let head = if digging {
            self.plan.destination
        } else {
            dig.progress = 0;
            dig.origin = s.me.at;
            let angle = (s.draw(w) % 360) as f32 * std::f32::consts::PI / 180.;
            let (dx, dz) = angle.sin_cos();
            [x + 2.25 * dx, y, z + 2.25 * dz]
        };
        if matches!(self.plan.goal, Goal::Roam | Goal::Rest | Goal::Forage)
            && self.alarm.is_none()
            && s.lead.is_none()
            && !s.ridden
            && !s.players.iter().any(|player| {
                player.active
                    && player.holds(TORCHFLOWER_SEEDS)
                    && dist(s.me.at, player.feet) < 9. * 9.
                    && terrain::loaded_line(
                        w,
                        above(s.me.at, s.me.eye_height()),
                        above(player.feet, 1.),
                    )
            })
            && dig.origin == s.me.at
            && dist(head, s.me.at) <= 9.
            && let Some(p) = site(w, s.me, head)
            && !dig.recent.contains(&p)
        {
            if !digging {
                self.navigation.clear_route();
                self.plan = Plan::wait(Goal::Forage, head);
            }
            dig.progress = dig.progress.saturating_add(1);
            if dig.progress < DIG_TICKS {
                return;
            }
            let seed = if s.draw(w) & 1 == 0 {
                TORCHFLOWER_SEEDS
            } else {
                PITCHER_POD
            };
            actions.push(Action::Drop(above(head, 0.2), Stack::one(seed)));
            if dig.recent.len() >= 20 {
                dig.recent.remove(0);
            }
            dig.recent.push(p);
            dig.wait = COOLDOWN;
        } else {
            dig.wait = 20;
        }
        dig.progress = 0;
        if self.plan.goal == Goal::Forage {
            self.plan = Plan::wait(Goal::Rest, s.me.at).until(s.now + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;

    const FEET: Point = [14.5, 110., 0.5];
    const HEAD: Point = [16.75, 110., 0.5];
    const SOIL: Cell = [16, 109, 0];

    fn pen() -> (World, Senses<'static>, Brain) {
        let mut w = World::new(5);
        for x in 13..=16 {
            for z in -1..=1 {
                w.set(x, 109, z, Dirt);
                w.set(x, 110, z, Air);
                w.set(x, 111, z, Air);
            }
        }
        let me = Mob::unowned(Creature::Sniffer, FEET, false);
        let s = Senses {
            trusted: None,
            me,
            others: &[],
            groups: &[],
            moved_pets: &[],
            players: &[],
            lead: None,
            mate: None,
            now: 200,
            night: false,
            sunny: false,
            sitting: false,
            ridden: false,
            jockey_chicken: false,
            seats: &crate::life::wildlife::NO_SEATS,
            work: None,
        };
        let mut brain = Brain::new(me, s.now);
        brain.plan = Plan::wait(Goal::Forage, HEAD);
        brain.digging = Some(Box::new(Digging {
            wait: 0,
            progress: DIG_TICKS - 1,
            origin: FEET,
            recent: vec![],
        }));
        (w, s, brain)
    }

    #[test]
    fn only_reachable_soil_under_the_snout_yields_one_of_the_two_seeds() {
        let (mut w, mut s, brain) = pen();
        let mut found = [false; 2];
        for soil in [
            Dirt,
            Grass,
            CoarseDirt,
            RootedDirt,
            Podzol,
            MossBlock,
            PaleMossBlock,
            Mud,
            MuddyMangroveRoots,
            MuddyMangroveRootsX,
            MuddyMangroveRootsZ,
        ] {
            w.set(16, 109, 0, soil);
            s.now += 1;
            let mut actions = vec![];
            brain.clone().sniff(&mut w, &s, &mut actions);
            let [Action::Drop(p, seed)] = actions.as_slice() else {
                panic!("{soil:?}")
            };
            assert_eq!(cell(*p), [16, 110, 0]);
            assert_eq!(at(&mut w, SOIL), soil);
            assert_eq!(*seed, Stack::one(seed.id));
            found[match seed.id {
                TORCHFLOWER_SEEDS => 0,
                PITCHER_POD => 1,
                _ => panic!("{seed:?}"),
            }] = true;
        }
        assert_eq!(found, [true; 2]);

        for soil in [Mycelium, Farmland, Stone, Air, Sand] {
            w.set(16, 109, 0, soil);
            assert_eq!(site(&mut w, s.me, HEAD), None, "{soil:?}");
        }
        w.set(16, 109, 0, Dirt);
        for (x, b) in [(15, Stone), (16, Water), (14, Water)] {
            w.set(x, 110, 0, b);
            assert_eq!(site(&mut w, s.me, HEAD), None);
            w.set(x, 110, 0, Air);
        }
        s.me.at[1] += 0.1;
        assert_eq!(site(&mut w, s.me, HEAD), None);
    }

    #[test]
    fn interruptions_abandon_the_dig_before_payout() {
        let (mut w, mut s, brain) = pen();
        let mut observer = super::Observer::at([13.5, 110., 0.5]);
        observer.hands[0] = Some(Stack::one(TORCHFLOWER_SEEDS));
        let viewers = [observer];
        for interruption in 0..5 {
            let mut b = brain.clone();
            s.lead = (interruption == 0).then_some(FEET);
            s.ridden = interruption == 1;
            s.players = if interruption == 2 { &viewers } else { &[] };
            if interruption == 3 {
                b.alarm = Some(brain::Alarm {
                    owner: 1,
                    origin: FEET,
                    until: 250,
                });
            }
            if interruption == 4 {
                w.set(16, 109, 0, Mycelium);
            }
            let mut actions = vec![];
            b.sniff(&mut w, &s, &mut actions);
            assert!(actions.is_empty(), "{interruption}");
            assert_eq!(b.digging.unwrap().progress, 0);
            assert_ne!(b.plan.goal, Goal::Forage);
        }
    }

    #[test]
    fn dig_and_last_twenty_locations_survive_reload_and_wait_eight_active_minutes() {
        let (mut w, mut s, mut brain) = pen();
        brain.digging.as_mut().unwrap().recent = (0..20).map(|x| [x, 10, 0]).collect();
        let reload = |b: &Brain| -> Brain {
            serde_json::from_slice(&serde_json::to_vec(b).unwrap()).unwrap()
        };
        let mut b = reload(&brain);
        let mut actions = vec![];
        b.sniff(&mut w, &s, &mut actions);
        assert_eq!(actions.len(), 1);
        let mut b = reload(&b);
        let memory = b.digging.as_ref().unwrap();
        assert_eq!(memory.recent.len(), 20);
        assert_eq!(memory.recent[0], [1, 10, 0]);
        assert_eq!(memory.recent.last(), Some(&SOIL));
        assert_eq!(memory.wait, 9600);
        for _ in 0..9600 {
            s.now += 1;
            b.sniff(&mut w, &s, &mut actions);
        }
        assert_eq!(b.digging.as_ref().unwrap().wait, 0);
        b.plan = brain.plan;
        b.digging.as_mut().unwrap().progress = DIG_TICKS - 1;
        b.sniff(&mut w, &s, &mut actions);
        assert_eq!(actions.len(), 1);
        assert_eq!(b.digging.as_ref().unwrap().progress, 0);
    }

    #[test]
    fn a_cold_snout_cannot_load_or_pay_from_an_unstreamed_patch() {
        let (mut w, mut s, brain) = pen();
        let mut observer = super::Observer::at(HEAD);
        observer.hands[0] = Some(Stack::one(TORCHFLOWER_SEEDS));
        let viewers = [observer];
        w.unload(rustcraft_voxel::ChunkPos::at(16, 0));
        assert!(w.loaded_block(SOIL).is_none());
        let mut actions = vec![];
        brain.clone().sniff(&mut w, &s, &mut actions);
        assert!(w.loaded_block(SOIL).is_none());
        assert!(actions.is_empty());
        s.players = &viewers;
        brain.clone().sniff(&mut w, &s, &mut actions);
        assert!(w.loaded_block(SOIL).is_none());
        assert!(actions.is_empty());
        assert_eq!(at(&mut w, SOIL), Dirt);
        s.players = &[];
        brain.clone().sniff(&mut w, &s, &mut actions);
        assert_eq!(actions.len(), 1);
    }
}
