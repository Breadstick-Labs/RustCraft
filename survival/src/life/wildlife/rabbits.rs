//! The hostile rabbit is a heritable coat. Naming one changes only its appearance.
use super::*;
use attention::Mark;
use brain::Focus;
use rustcraft_voxel::machines::PressureBody;

pub(super) const KILLER: u8 = 7;
pub(super) const DAMAGE: u8 = 8;

impl crate::life::Actor {
    pub(super) fn killer_rabbit(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Rabbit) | Body::Young(Creature::Rabbit)
        ) && self.fleece & 15 == KILLER
    }
}

impl Mob {
    pub(super) fn killer_rabbit(self) -> bool {
        self.kind == Creature::Rabbit && self.appearance & 15 == KILLER
    }
}

impl Life {
    pub(super) fn killer_rabbit_arrival(&mut self, feet: Point, young: bool) {
        let kind = Creature::Rabbit;
        self.entity(
            feet,
            if young {
                Body::Young(kind)
            } else {
                Body::Creature(kind)
            },
            kind.max_hp(),
        );
        self.entities.last_mut().unwrap().fleece = KILLER;
        self.names.insert(self.next_id, "The Killer Bunny".into());
    }

    pub(in crate::life) fn summon_killer_rabbit(
        &mut self,
        w: &mut World,
        [x, y, z]: Cell,
        mut players: impl Iterator<Item = Point>,
    ) -> Result<String, &'static str> {
        if !self.may_spawn(Creature::Rabbit) {
            return Err("Animal spawning is disabled or the entity limit is full");
        }
        let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        let rabbit = Mob::unowned(Creature::Rabbit, feet, false);
        if !w.contains_y(y)
            || terrain::floor_here(w, rabbit) != Some(feet[1])
            || !self.spawn_room(w, rabbit)
            || players.any(|p| {
                rabbit
                    .pressure_body()
                    .overlaps(feet, PressureBody::Player, p)
            })
        {
            return Err("Aim at a flat block with room above it");
        }
        self.killer_rabbit_arrival(feet, false);
        Ok("Summoned The Killer Bunny".into())
    }
}

impl Brain {
    pub(super) fn hunt_as_rabbit(&self, w: &mut World, s: &Senses, difficulty: Difficulty) -> Plan {
        if s.mate.is_some() {
            return self.farm_animal(w, s);
        }
        let player = if difficulty == Difficulty::Peaceful {
            None
        } else {
            self.alarm
                .and_then(|a| Mark::find(s, Focus::Player(a.owner)))
                .filter(|m| m.visible(w, s.me))
                .or_else(|| Mark::acquire_player(w, s))
        };
        let Some(mark) = player.or_else(|| {
            s.visible_kind(w, attention::REACH, Creature::Wolf)
                .map(Mark::creature)
        }) else {
            return self.farm_animal(w, s);
        };
        Plan::go(Goal::Pursue, mark.feet, 0.14)
            .within(0.9)
            .target(mark.focus)
            .until(s.now + 1)
    }
}
