//! Parrot hearing does not depend on pathfinding or line of sight.
use super::*;
mod shoulders;
pub(super) use shoulders::Perch;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub(super) struct Bird {
    #[serde(default)]
    ready: u8,
    music: Option<(Cell, u64)>,
    echo: Option<(u8, u64)>,
}

impl Brain {
    pub(in crate::life) fn parrot_pose(
        &self,
        now: u64,
    ) -> (bool, Option<bool>, Option<ParrotCall>) {
        let Some(bird) = self
            .bird
            .as_deref()
            .filter(|_| self.kind == Creature::Parrot)
        else {
            return (false, None, None);
        };
        let call = bird
            .echo
            .filter(|(_, until)| now < *until)
            .and_then(|(code, _)| ParrotCall::decode(code));
        (bird.music.is_some(), None, call)
    }
}

fn audible(at: Point, source: Point, radius: f32, height: f32) -> bool {
    // Intersect the speaker's bounds with the bird's expanded box.
    (at[0] - source[0]).abs() < 20.25 + radius
        && (at[2] - source[2]).abs() < 20.25 + radius
        && at[1] - 20. < source[1] + height
        && at[1] + 20.9 > source[1]
}

impl Life {
    fn imitation(&self, at: Point, mobs: &[(usize, Mob)], random: u64) -> Option<u8> {
        let mut selected = None;
        let mut count = 0;
        let mut consider = |call: ParrotCall| {
            if let Some(code) = call.index() {
                count += 1;
                if mix(random ^ count).is_multiple_of(count) {
                    selected = Some(code);
                }
            }
        };
        for &(_, mob) in mobs {
            if mob.kind == Creature::Parrot || !audible(at, mob.at, mob.radius(), mob.height()) {
                continue;
            }
            consider(if mob.infected {
                ParrotCall::ZombieVillager
            } else {
                ParrotCall::Mob(mob.kind)
            });
        }
        if let Some(dragon) = &self.encounter.dragon
            && dragon.health != 0
            && audible(at, dragon.position, 8., 8.)
        {
            consider(ParrotCall::EnderDragon);
        }
        selected
    }

    pub(super) fn listen_parrot(&mut self, w: &World, s: &Senses) {
        let now = s.now;
        let me = s.me;
        let random = mix(now ^ mix(me.id));
        // One chance per 400 ticks to listen, then a coin toss to imitate.
        // Most turns do no speaker search, even in crowds.
        let echo = random
            .is_multiple_of(800)
            .then(|| self.imitation(me.at, s.others, random))
            .flatten();
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, now));
        let bird = brain.bird.get_or_insert_with(Default::default);
        bird.ready = bird.ready.saturating_add(1).min(100);
        if let Some(code) = echo
            && bird.echo.is_none_or(|(_, until)| until < now)
        {
            bird.echo = Some((code, now + 8));
        }
        // Remember the start event. Passing a running jukebox later does
        // not start a dance, and a replacement record is a separate event.
        let boxes = &self.furnishings.records;
        let playing = |p: Cell, start: u64| {
            let center = p.map(|x| x as f32 + 0.5);
            dist(me.at, center) < 3.46 * 3.46
                && w.loaded_block(p) == Some(Block::Jukebox)
                && boxes.get(&p).is_some_and(|record| {
                    record.started == start && start <= now && record.playing(now)
                })
        };
        if !bird.music.is_some_and(|(p, start)| playing(p, start)) {
            bird.music = crate::furnishings::within(boxes, me.at, 4)
                .find(|&(&p, record)| {
                    now.saturating_sub(record.started) <= 1 && playing(p, record.started)
                })
                .map(|(&p, record)| (p, record.started));
        }
    }
}
