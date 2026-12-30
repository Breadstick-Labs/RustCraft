mod landing;
use crate::life::{Cell, Explorer, Life, Point};
use rustcraft_voxel::{Block, Generator, World, portals};
use serde::{Deserialize, Serialize};
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Dimension {
    #[default]
    Overworld,
    Nether,
    End,
}
impl Dimension {
    pub fn of(w: &World) -> Self {
        match w.generator() {
            g if g.is_nether() => Self::Nether,
            g if g.is_end() => Self::End,
            _ => Self::Overworld,
        }
    }
    pub fn generator(self) -> Generator {
        match self {
            Self::Overworld => Generator::CURRENT,
            Self::Nether => Generator::Nether,
            Self::End => Generator::End,
        }
    }
    pub fn generator_for(self, home: Generator) -> Generator {
        match self {
            Self::Overworld => home,
            Self::Nether => home.nether(),
            Self::End => home.end(),
        }
    }
    pub fn file_prefix(self) -> &'static str {
        match self {
            Self::Overworld => "overworld",
            Self::Nether => "nether",
            Self::End => "end",
        }
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Journey {
    pub dimension: Dimension,
    #[serde(default)]
    pub ending: crate::encounter::Ending,
    charge: u8,
    cooldown: u16,
    /// A recovery compass follows its present bearer, even after trade.
    #[serde(default)]
    last_death: Option<(Dimension, Cell)>,
    /// Only a real outbound crossing starts a return-distance measurement.
    #[serde(default, with = "rustcraft_voxel::player::checkpoint")]
    nether_origin: Option<Point>,
    // Transient cause of the same-tick transfer. Death also returns home,
    // and the persisted ending flag only controls the first showing.
    #[serde(skip)]
    crossed_exit: bool,
    // Like crossed_exit, this notice must survive source cleanup but use
    // the destination clock. It is consumed in the same simulation step.
    #[serde(skip)]
    pub(crate) missing_anchor: bool,
    /// Derived from the saved Overworld when resuming or entering a portal.
    /// The host also supplies it to graphical clients away from home.
    #[serde(skip)]
    pub home_emeralds: bool,
    // Regional Nether and End terrain is shared by several home profiles.
    // Only the authority needs this flag. Gear carries the live table quote.
    #[serde(skip)]
    home_fields: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Travel {
    pub dest: Dimension,
    pub from: Cell,
    pub return_home: bool,
}
impl Journey {
    pub(crate) fn died_at(&mut self, at: Cell) {
        self.last_death = Some((self.dimension, at));
    }

    pub fn recovery_target(&self) -> Option<Cell> {
        let (layer, at) = self.last_death?;
        (layer == self.dimension).then_some(at)
    }

    /// Derive progression rules from the verified Overworld on every resume
    /// or connection, including players who saved while visiting another realm.
    pub fn set_home(&mut self, home: Generator) {
        self.home_emeralds = home.has_emeralds();
        self.home_fields = home.has_fields();
    }

    /// The host applies home progression rules to shared destination
    /// generators. A remote enchanting menu reads its replicated offer.
    pub fn fields_rules(&self, here: Generator) -> bool {
        if here.is_overworld() {
            here.has_fields()
        } else {
            self.home_fields
        }
    }

    pub fn emerald_market(&self, here: Generator) -> bool {
        match here {
            g if !g.is_overworld() => self.home_emeralds,
            _ => here.has_emeralds(),
        }
    }

    pub fn teleported(&mut self, dimension: Dimension) {
        self.nether_origin = None;
        self.dimension = dimension;
        self.crossed_exit = false;
        self.charge = 0;
        self.cooldown = 10;
    }
    pub fn contact(&mut self, w: &mut World, p: Point) -> Option<Travel> {
        let [x, y, z] = p.map(|v| v.floor() as i32);
        let b = w.get(x, y, z);
        if self.cooldown > 0 {
            if matches!(b, Block::NetherPortal | Block::EndPortal) {
                self.cooldown = 10
            } else {
                self.cooldown -= 1
            }
            return None;
        }
        let dest = match b {
            Block::NetherPortal
                if self.dimension != Dimension::End && portals::active_at(w, [x, y, z]) =>
            {
                self.charge = self.charge.saturating_add(1);
                if self.charge < 80 {
                    return None;
                }
                if self.dimension == Dimension::Nether {
                    Dimension::Overworld
                } else {
                    Dimension::Nether
                }
            }
            Block::EndPortal if self.dimension != Dimension::Nether => {
                if self.dimension == Dimension::End {
                    Dimension::Overworld
                } else {
                    Dimension::End
                }
            }
            _ => {
                self.charge = 0;
                return None;
            }
        };
        let return_home = self.dimension == Dimension::End;
        if dest == Dimension::Nether {
            self.nether_origin = Some(p);
        }
        self.crossed_exit = return_home;
        if return_home && self.ending == crate::encounter::Ending::Unseen {
            self.ending = crate::encounter::Ending::Reading;
        }
        self.cooldown = 80;
        self.charge = 0;
        self.dimension = dest;
        Some(Travel {
            dest,
            from: [x, y, z],
            return_home,
        })
    }
}
impl Life {
    pub fn arrive(&mut self, world: &mut World, a: &mut Explorer, t: Travel) -> Point {
        // A local preview can run between arrival and the next authority tick.
        a.arrive_combat(self.time);
        a.visible_blindness(self.blindness(a.owner));
        // Re-entering a parked layer is distinct from resuming a save
        // in that same layer, where the current throw is still valid.
        self.cancel_pearls(a.owner);
        let crossed_exit = std::mem::take(&mut a.journey.crossed_exit);
        if std::mem::take(&mut a.journey.missing_anchor) && t.return_home {
            a.interaction.notice = Some((crate::life::Feedback::AnchorMissing, self.time));
        }
        if t.return_home && crossed_exit {
            a.journal.award(crate::progress::Goal::Dragon);
        }
        match t.dest {
            Dimension::Nether => {
                a.journal.award(crate::progress::Goal::Nether);
            }
            Dimension::End => {
                a.journal.award(crate::progress::Goal::End);
            }
            _ => {}
        }
        a.mount = None;
        a.reset_fall();
        let landing = match t.dest {
            Dimension::Nether if t.return_home => self
                .spawn_at_anchor(world, a, !crossed_exit)
                .unwrap_or_else(|| rustcraft_voxel::player::Player::at_spawn(world).feet),
            Dimension::End => self.end_landing(world),
            Dimension::Overworld if t.return_home => a.home_position(world),
            dest => self.linked_landing(world, t.from, dest == Dimension::Nether),
        };
        if (t.dest != Dimension::Nether || t.return_home)
            && let Some(start) = a.journey.nether_origin.take()
            && !t.return_home
            && t.dest == Dimension::Overworld
            && (start[0] - landing[0]).hypot(start[2] - landing[2]) >= 7000.
        {
            a.achieve(crate::progress::Goal::FastTravel);
        }
        landing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Goal;

    #[test]
    fn fast_travel_compares_portal_entry_with_the_actual_return_landing() {
        let mut w = World::new(67);
        let mut nether = World::with_generator(67, Generator::Nether);
        let origin = portals::build_gate(&mut w, [0, 95, 0]);
        let mut away = Life::default();
        away.gates
            .push(portals::build_gate(&mut nether, [0, 95, 0]));
        portals::build_gate(&mut nether, [875, 95, 0]);
        for (distance, interrupt, earns) in [
            (6999, false, false),
            (7000, true, false),
            (7000, false, true),
        ] {
            let mut a = Explorer::default();
            let mut home = Life::default();
            let destination = portals::build_gate(&mut w, [distance, 95, 0]);
            home.gates.extend([origin, destination]);
            for _ in 0..79 {
                assert!(a.journey.contact(&mut w, [0.5, 95., 0.5]).is_none());
            }
            let out = a.journey.contact(&mut w, [0.5, 95., 0.5]).unwrap();
            assert_eq!(out.dest, Dimension::Nether);
            assert!(!a.journal.has(Goal::Nether));
            away.arrive(&mut nether, &mut a, out);
            assert!(a.journal.has(Goal::Nether));
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
            if interrupt {
                a.journey.teleported(Dimension::Nether);
            }
            for _ in 0..80 {
                a.journey.contact(&mut nether, [875.5, 95., 2.5]);
            }
            let inbound = (0..80)
                .find_map(|_| a.journey.contact(&mut nether, [875.5, 95., 0.5]))
                .unwrap();
            assert!(!a.journal.has(Goal::FastTravel));
            let landing = home.arrive(&mut w, &mut a, inbound);
            assert_eq!(landing[0], distance as f32 + 0.5);
            assert_eq!(a.journal.has(Goal::FastTravel), earns);
            a.gear.assert_xp(if earns { 100 } else { 0 });
            assert!(a.journey.nether_origin.is_none());
            w.set(distance, 95, 0, Block::Air);
        }
    }
}
