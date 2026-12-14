//! The wharf clue is shared. The crossing, choice and payment are personal.
//! Solo saves and identity-bound host checkpoints store the same state.
use super::{
    Aim, Cell, Explorer, Life, Outcome, Point, Stack, World, at, cell,
    mill::{REED, Status},
};
use crate::progress::Mode;
use rustcraft_voxel::{
    Block, Generator,
    millwater::{self, COFFER, SUN, TIDE},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Notice {
    NeedReeds,
    Empty,
    Full,
    Sold,
    WrongDesk,
    NeedClue,
    NeedCrossing,
    Choose,
    MakeRoom,
    NoLanding,
    Home,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Reward {
    Waylamp,
    Dayglass,
}

impl Reward {
    fn stack(self) -> Stack {
        match self {
            Self::Waylamp => Stack::one(126),
            Self::Dayglass => Stack {
                count: 4,
                ..Stack::one(127)
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    #[default]
    Wharf,
    Clue,
    Inlet,
    Diving,
    Through,
    Landed,
    Chosen(Reward),
    Claimed(Reward),
}

/// Only this player's progress is replicated. The miller's work and other
/// buyers' identities stay on the host.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Trail {
    pub status: Status,
    pub stage: Stage,
    pub notice: Option<(Notice, u64)>,
}

impl Trail {
    pub(super) fn tell(&mut self, notice: Notice, time: u64) {
        self.notice = Some((notice, time + 70));
    }

    pub fn has_lead(&self) -> bool {
        self.stage != Stage::Wharf
    }

    pub(super) fn share_clue(&mut self) {
        if !self.has_lead() {
            self.stage = Stage::Clue;
        }
    }

    fn cross(&mut self, w: &mut World, feet: Point) {
        use Stage::*;
        if !matches!(self.stage, Clue | Inlet | Diving | Through) {
            return;
        }
        let [x, y, z] = cell([feet[0], feet[1] + 1.62, feet[2]]);
        if !(33..=51).contains(&x) || !(-3..=3).contains(&z) {
            self.stage = Clue;
            return;
        }
        let h = millwater::deck(w.seed());
        let eye = w.get(x, y, z);
        let wet = matches!(eye, Block::Water | Block::FlowingWater);
        // Credit the two ends of the submerged opening in order. Digging
        // straight down to the hall does not count as crossing the inlet.
        self.stage = match (self.stage, x) {
            (_, 33..=39) if (h - 1..=h + 3).contains(&y) => Inlet,
            (Inlet | Diving, 40..=42) if wet && y == h && z.abs() <= 1 => Diving,
            (Diving | Through, 43) if wet && y == h && z.abs() <= 1 => Through,
            (Through, 44..=46) if (h..=h + 3).contains(&y) => Through,
            (Through, 47..=51) if eye == Block::Air && (h + 1..=h + 4).contains(&y) => Landed,
            _ => Clue,
        };
    }
}

fn landing(w: &mut World) -> Option<Point> {
    let h = millwater::deck(w.seed());
    for z in [0, 1] {
        for x in [28, 27, 29, 26, 30, 25, 24, 23] {
            // Never excavate through a player's building or land inside a
            // gate, fire, water or a partial support.
            if matches!(
                w.get(x, h, z),
                Block::Planks
                    | Block::Stone
                    | Block::Grass
                    | Block::Dirt
                    | Block::StoneBricks
                    | Block::Cobblestone
                    | Block::Log
            ) && w.get(x, h + 1, z) == Block::Air
                && w.get(x, h + 2, z) == Block::Air
            {
                return Some([x as f32 + 0.5, (h + 1) as f32, z as f32 + 0.5]);
            }
        }
    }
    None
}

impl Life {
    pub(super) fn visit_mill(&self, w: &mut World, a: &mut Explorer, feet: Point) {
        if a.trail.notice.is_some_and(|(_, until)| until <= self.time) {
            a.trail.notice = None;
        }
        if w.generator() != Generator::Millwater {
            return;
        }
        if let Some(mill) = &self.mill {
            if mill.last_buyer.is_some() {
                a.trail.share_clue();
            }
            a.trail.status = mill.status;
        }
        a.trail.cross(w, feet);
    }

    fn return_to_wharf(&mut self, w: &mut World, a: &mut Explorer, feet: Point, out: &mut Outcome) {
        if let Some(destination) = landing(w) {
            self.depart(a, feet);
            a.last_height = None;
            a.falling = false;
            out.teleport = Some(destination);
            a.trail.tell(Notice::Home, self.time);
        } else {
            a.trail.tell(Notice::NoLanding, self.time);
        }
    }

    pub(super) fn use_hall(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        target: Cell,
        out: &mut Outcome,
    ) -> bool {
        use Stage::*;
        let b = at(w, target);
        if w.generator() != Generator::Millwater {
            return false;
        }
        if b == Block::Waylamp {
            self.return_to_wharf(w, a, aim.feet, out);
            return true;
        }
        if !b.is_hall_fixture() {
            return false;
        }
        let [x, y, z] = target;
        if y != millwater::deck(w.seed()) + 1 || a.mode == Mode::Creative {
            return true;
        }
        let seal = match ([x, z], b) {
            (TIDE, Block::TideSeal) => Some(Reward::Waylamp),
            (SUN, Block::SunSeal) => Some(Reward::Dayglass),
            (COFFER, Block::HallCoffer) => None,
            _ => return true,
        };
        let t = &mut a.trail;
        t.notice = None;
        match (t.stage, seal) {
            (Wharf, _) => t.tell(Notice::NeedClue, self.time),
            (Clue | Inlet | Diving | Through, _) => t.tell(Notice::NeedCrossing, self.time),
            (Landed, None) => t.tell(Notice::Choose, self.time),
            (Landed | Chosen(_), Some(prize)) => t.stage = Chosen(prize),
            (Chosen(prize), None) => {
                // A full inventory (including a partial Dayglass merge)
                // preserves both the choice and the entire original pack.
                let mut items = a.pack.items.clone();
                if items.insert(prize.stack()).is_none() {
                    a.pack.items = items;
                    t.stage = Claimed(prize);
                } else {
                    t.tell(Notice::MakeRoom, self.time);
                }
            }
            (Claimed(_), Some(_)) => self.return_to_wharf(w, a, aim.feet, out),
            (Claimed(_), None) => {}
        }
        true
    }
}

/// Players and text agents get the same short, local instructions. These are
/// independent of sound, camera motion, texture packs and the player's bearing.
pub type Hint = (&'static str, &'static str);

impl Explorer {
    pub fn millwater_hint(&self, world: &World, feet: Point, target: Block) -> Option<Hint> {
        use Stage::*;
        if world.generator() != Generator::Millwater {
            return None;
        }
        if let Some((notice, _)) = self.trail.notice {
            return Some(match notice {
                Notice::NeedReeds => ("Mill counter", "Hold 2 Sunreed and use the sheaf"),
                Notice::Empty => ("Basket empty", "Keep your reeds for the next delivery"),
                Notice::Full => (
                    "Make room for 2 bread",
                    "Your Sunreed is still in your pack",
                ),
                Notice::Sold => (
                    "2 bread · A clue for everyone",
                    "Sink under the arch past the pier",
                ),
                Notice::WrongDesk => ("Spare mill counter", "Set one under the wharf roof"),
                Notice::NeedClue => ("The hall is sealed", "Trade Sunreed at the wharf first"),
                Notice::NeedCrossing => (
                    "Follow the miller's clue",
                    "Dive through the arch from the pier",
                ),
                Notice::Choose => ("Choose a seal first", "Arch for travel · Sun for light"),
                Notice::MakeRoom => ("Reward waiting", "Free a slot and use the sheaf again"),
                Notice::NoLanding => ("Wharf blocked", "Clear two blocks above the boardwalk"),
                Notice::Home => match self.trail.stage {
                    Claimed(Reward::Waylamp) => {
                        ("Back at Millwater", "Place the lamp to travel here again")
                    }
                    _ => ("Back at Millwater", "Follow the posts back to spawn"),
                },
            });
        }
        if target == Block::Waylamp {
            return Some(("Waylamp", "Use to return to the wharf"));
        }
        if self.mode == Mode::Creative {
            return None;
        }
        let [x, y, z] = cell(feet);
        if !(4..=78).contains(&x) || !(-11..=11).contains(&z) {
            return None;
        }
        let h = millwater::deck(world.seed());
        if y < h - 4 || y > h + 5 {
            return None;
        }
        if x < 17 {
            return (z.abs() <= 2 && !matches!(self.trail.stage, Claimed(_)))
                .then_some(("Millwater Reach", "Follow the paired posts to the wharf"));
        }
        if x <= 32 && (target == Block::MillCounter || !self.trail.has_lead()) {
            return Some(match self.trail.status {
                Status::Missing => ("Mill counter missing", "Set a counter under the wharf roof"),
                Status::Ready if target == Block::MillCounter => {
                    ("2 Sunreed for 2 bread", "Hold the reeds and use the sheaf")
                }
                Status::Ready
                    if self
                        .pack
                        .items
                        .belt
                        .iter()
                        .flatten()
                        .any(|s| s.id == REED && s.count >= 2) =>
                {
                    (
                        "1 / 3   Millwater wharf",
                        "Use 2 Sunreed on the sheaf counter",
                    )
                }
                Status::Ready => (
                    "1 / 3   Millwater wharf",
                    "Cut 2 Sunreed behind the counter",
                ),
                Status::Waiting => ("Waiting for Sunreed", "Keep the clay beds lit and watered"),
                Status::Harvesting => ("Basket empty", "The miller is harvesting Sunreed"),
                Status::Returning => ("Basket empty", "The miller is bringing a new basket"),
                Status::Blocked => (
                    "Miller's path blocked",
                    "Clear the way to the reeds and back",
                ),
                Status::Sleeping => ("Mill closed for the night", "The miller returns at dawn"),
                Status::Unstaffed => ("No miller on duty", "Leave space behind the counter"),
            });
        }
        if x <= 46 {
            return match self.trail.stage {
                Wharf => Some(("The flooded arch", "Trade Sunreed under the wharf roof")),
                Clue | Inlet if x < 33 => Some((
                    "2 / 3   The miller's clue",
                    "Sink under the arch past the pier",
                )),
                Through => Some(("Air ahead", "Swim up and jump onto the ledge")),
                _ if z.abs() <= 3 => {
                    Some(("2 / 3   The flooded arch", "Move forward without jumping"))
                }
                _ => None,
            };
        }
        if z.abs() > 6 {
            return None;
        }
        Some(match self.trail.stage {
            Wharf => ("The hall is sealed", "Trade Sunreed at the wharf first"),
            Clue | Inlet | Diving | Through => {
                ("Crossing incomplete", "Enter the low arch from the pier")
            }
            Landed if x < 65 => ("2 / 3   Dry landing", "Cross the plank bridge to the hall"),
            Landed if target == Block::TideSeal => (
                "Waylamp · Return to the wharf",
                "Use this seal to select a lamp",
            ),
            Landed if target == Block::SunSeal => (
                "Dayglass · Four lights",
                "Use this seal to select four blocks",
            ),
            Landed => ("3 / 3   Choose a seal", "Arch for travel · Sun for light"),
            Chosen(Reward::Waylamp) => ("Waylamp selected", "Use the middle sheaf to collect"),
            Chosen(Reward::Dayglass) => ("4 Dayglass selected", "Use the middle sheaf to collect"),
            Claimed(Reward::Waylamp) => ("Waylamp collected", "Use either seal to go home"),
            Claimed(Reward::Dayglass) => ("4 Dayglass collected", "Use either seal to go home"),
        })
    }
}
