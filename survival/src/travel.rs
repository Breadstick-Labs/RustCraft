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
            Generator::Nether => Self::Nether,
            Generator::End => Self::End,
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
}
#[derive(Clone, Copy, Debug)]
pub struct Travel {
    pub dest: Dimension,
    pub from: Cell,
    pub return_home: bool,
}
impl Journey {
    pub fn teleported(&mut self, dimension: Dimension) {
        self.dimension = dimension;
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
            Block::NetherPortal if self.dimension != Dimension::End => {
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
        match t.dest {
            Dimension::Nether => {
                a.journal.award(crate::progress::Goal::Nether);
            }
            Dimension::End => {
                a.journal.award(crate::progress::Goal::End);
            }
            Dimension::Overworld
                if t.return_home && a.journey.ending == crate::encounter::Ending::Reading =>
            {
                a.journal.award(crate::progress::Goal::Dragon);
            }
            _ => {}
        }
        let goal = match t.dest {
            Dimension::End => rustcraft_voxel::realms::END_ARRIVAL,
            Dimension::Overworld if t.return_home => a
                .bed
                .filter(|&[x, y, z]| world.get(x, y, z).launch_id() == 26)
                .map(|[x, y, z]| [x, y + 1, z])
                .unwrap_or_else(|| world.generator().spawn(world.seed())),
            dest => {
                let target = portals::scale_nether(t.from, dest == Dimension::Nether);
                let distance = |p: Cell| {
                    p.into_iter()
                        .zip(target)
                        .map(|(a, b)| i64::from(a.abs_diff(b)).pow(2))
                        .sum::<i64>()
                };
                let found = self
                    .gates
                    .iter()
                    .copied()
                    .filter(|p| {
                        p[0].abs_diff(target[0]) <= 128
                            && p[2].abs_diff(target[2]) <= 128
                            && world.get(p[0], p[1], p[2]) == Block::NetherPortal
                    })
                    .min_by_key(|p| distance(*p));
                found.unwrap_or_else(|| {
                    let mut best = target;
                    best[1] = best[1].clamp(5, 119);
                    if let Some(y) = (4..120)
                        .filter(|&y| {
                            world.get(best[0], y - 1, best[2]).is_solid()
                                && world.get(best[0], y, best[2]) == Block::Air
                                && world.get(best[0], y + 1, best[2]) == Block::Air
                        })
                        .min_by_key(|y| y.abs_diff(best[1]))
                    {
                        best[1] = y;
                    }
                    let gate = portals::build_gate(world, best);
                    self.gates.push(gate);
                    gate
                })
            }
        };
        a.mount = None;
        a.reset_fall();
        [goal[0] as f32 + 0.5, goal[1] as f32, goal[2] as f32 + 0.5]
    }
}
