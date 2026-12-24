//! Leads live in the dimension, separate from an animal's owner or rider.
//! A subject has at most one incoming link. Anchor changes never mint items.
use super::*;
use rustcraft_voxel::vehicles::VehicleKind;
use std::collections::BTreeMap;

const LEAD: u16 = 420;
const SHEARS: u16 = 359;
const LENGTH: f32 = 12.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Subject {
    Mob(u64),
    Boat(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Anchor {
    Player(u64),
    Fence(Cell),
    Other(Subject),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Link {
    subject: Subject,
    holder: Anchor,
    // Remember the last drop point if a boat or animal disappears mid-step.
    last: Point,
    paid: bool,
}

impl Link {
    pub(super) fn escort(llama: u64, trader: u64, at: Point) -> Self {
        Self {
            subject: Subject::Mob(llama),
            holder: Anchor::Other(Subject::Mob(trader)),
            last: at,
            paid: true,
        }
    }

    pub(super) fn holds(self, id: u64) -> bool {
        self.subject == Subject::Mob(id)
    }

    pub(super) fn resident_holder(self) -> Option<u64> {
        if let Anchor::Other(Subject::Mob(id)) = self.holder {
            Some(id)
        } else {
            None
        }
    }

    pub(super) fn held_by(self, id: u64, anchor: u64) -> bool {
        self.holds(id) && self.holder == Anchor::Other(Subject::Mob(anchor))
    }
}

/// Endpoints only. Neither account identifiers nor ownership travel with the rope.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LeadView {
    pub from: Point,
    pub to: Point,
    pub local: bool,
    pub knot: bool,
}

fn lift(mut at: Point, height: f32) -> Point {
    at[1] += height;
    at
}

fn knot([x, y, z]: Cell) -> Point {
    [x as f32 + 0.5, y as f32 + 13. / 16., z as f32 + 0.5]
}

// A loop is slightly wider than its supporting post. Use the same
// sixteenth-block ray test as picking so the exposed edges work too.
fn knot_hit(links: &[Link], eye: Point, direction: Point, reach: f32) -> Option<(Cell, f32)> {
    const BOUNDS: rustcraft_voxel::shape::Bounds = rustcraft_voxel::shape::Bounds {
        min: [5, 9, 5],
        max: [11, 17, 11],
    };
    links
        .iter()
        .filter_map(|link| {
            let Anchor::Fence(p) = link.holder else {
                return None;
            };
            let local: Point = std::array::from_fn(|i| eye[i] - p[i] as f32);
            Some((p, BOUNDS.ray(local.into(), direction.into(), reach)?))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

// Sweep the whole step. Only check intervening surfaces for potential
// contacts. The post can occupy part of the same cell as the knot.
pub(super) fn crossed_knot(
    links: &[Link],
    w: &mut World,
    start: Point,
    end: Point,
) -> Option<Cell> {
    let step = std::array::from_fn(|i| end[i] - start[i]);
    let (post, t) = knot_hit(links, start, step, 1.)?;
    let count = (dist(start, end).sqrt() * t * 4.).ceil().clamp(1., 24.) as usize;
    let mut checked = None;
    for n in 0..=count {
        let p = cell(std::array::from_fn(|i| {
            start[i] + step[i] * t * n as f32 / count as f32
        }));
        if checked != Some(p)
            && at(w, p).is_solid()
            && rustcraft_voxel::player::surface_distance(w, p, start, step).is_some_and(|d| d < t)
        {
            return None;
        }
        checked = Some(p);
    }
    Some(post)
}

fn fence(block: Block) -> bool {
    matches!(block.launch_id(), 85 | 113)
}

fn neck(e: &Entity) -> Option<(Subject, Point)> {
    use Creature::*;
    let (kind, scale) = match e.body {
        Body::Creature(k) => (k, 1.),
        Body::Young(k) if k.horse_mount() => (k, 1.),
        Body::Young(GlowSquid) => (GlowSquid, 0.625),
        Body::Young(Bee) => (Bee, 0.5),
        Body::Young(k) => (k, 0.58),
        Body::SaddledPig => (Pig, 1.),
        Body::Vehicle(
            VehicleKind::Boat | VehicleKind::WoodBoat(_) | VehicleKind::ChestBoat(_),
            _,
        ) => {
            return Some((Subject::Boat(e.id), lift(e.at, 0.32)));
        }
        _ => return None,
    };
    let height = match kind {
        Chicken => 0.48,
        Wolf | Pig | Squid => 0.74,
        Frog if matches!(e.body, Body::Young(_)) => return None,
        Cat | Ocelot | Fox | Parrot | Allay | Axolotl | Frog | Sniffer | Dolphin | Nautilus
        | ZombieNautilus | Armadillo | Goat => {
            let height = kind.species().dimensions(matches!(e.body, Body::Young(_)))[1];
            return Some((Subject::Mob(e.id), lift(e.at, height * 0.825)));
        }
        GlowSquid => 0.55,
        Bee => 0.25,
        SulfurCube if e.fleece & 16 != 0 => 0.49,
        Cow | Sheep | Mooshroom => 1.12,
        k if k.horse_mount() => k.species().dimensions(matches!(e.body, Body::Young(_)))[1] * 0.825,
        SnowGolem => 1.45,
        _ => return None,
    };
    Some((Subject::Mob(e.id), lift(e.at, height * scale)))
}

// A trader can hold the ropes of its escorts. It cannot be roped.
fn endpoint(e: &Entity) -> Option<(Subject, Point)> {
    if matches!(e.body, Body::Creature(Creature::WanderingTrader)) {
        Some((Subject::Mob(e.id), lift(e.at, 1.05)))
    } else {
        neck(e)
    }
}

impl Life {
    fn on_lead(&self, target: Subject) -> Option<usize> {
        self.leads.iter().position(|l| l.subject == target)
    }

    // Remove the link before spawning a drop. Repeated attacks or simultaneous
    // handoffs therefore cannot recover the same coil more than once.
    fn unclip(&mut self, i: usize, recover: bool) {
        let link = self.leads.swap_remove(i);
        if let Subject::Mob(id) = link.subject
            && let Anchor::Other(Subject::Mob(_)) = link.holder
            && let Some(brain) = self.brains.get_mut(&id)
        {
            brain.leave_caravan();
        }
        if recover && link.paid {
            self.drop_stack(link.last, Stack::one(LEAD));
        }
    }

    fn release_at(&mut self, holder: Anchor, recover: bool) {
        for i in (0..self.leads.len()).rev() {
            if self.leads[i].holder == holder {
                self.unclip(i, recover);
            }
        }
    }

    pub(super) fn unclip_resident(&mut self, id: u64) {
        let resident = Subject::Mob(id);
        self.release_at(Anchor::Other(resident), true);
        if let Some(i) = self.on_lead(resident) {
            self.unclip(i, true);
        }
    }

    pub(super) fn retire_escort(&mut self, id: u64, trader: bool) {
        let resident = Subject::Mob(id);
        self.release_at(Anchor::Other(resident), !trader);
        if let Some(i) = self.on_lead(resident) {
            self.unclip(i, false);
        }
    }

    pub(super) fn release_leads(&mut self, owner: u64) {
        self.release_at(Anchor::Player(owner), true);
    }

    pub(super) fn cut_knot(&mut self, post: Cell) {
        self.release_at(Anchor::Fence(post), true);
    }

    fn hand_off(&mut self, from: Anchor, to: Anchor) {
        for link in &mut self.leads {
            if link.holder == from {
                link.holder = to;
            }
        }
    }

    fn would_cycle(&self, mut end: Subject, owner: u64) -> bool {
        for _ in 0..=self.leads.len() {
            let Some(i) = self.on_lead(end) else {
                return false;
            };
            match self.leads[i].holder {
                Anchor::Other(next) => end = next,
                other => return other == Anchor::Player(owner),
            }
        }
        true
    }

    pub(super) fn handle_lead(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
        attack: bool,
    ) -> bool {
        let ticket = actor.craft_ticket();
        let hand = &mut actor.pack.items.belt[aim.slot];
        let held = hand.map_or(0, |s| s.id);
        if self.leads.is_empty() && (attack || held != LEAD) {
            return false;
        }
        let creative = actor.mode == crate::progress::Mode::Creative;
        let owner = Anchor::Player(actor.owner);
        let carrying = self.leads.iter().any(|l| l.holder == owner);
        let sneak = player.is_some_and(|p| p.sneaking);
        let animal = self.animal_target(w, aim, player);
        let (eye, reach) = mechanisms::craft_ray(w, aim, player);
        let boat = self
            .fleet
            .target_except(eye, aim.direction, reach.min(4.), ticket);
        let target = if let Some(index) = animal {
            let e = &self.entities[index];
            let Some((subject, _)) = neck(e) else {
                return false;
            };
            let angry = matches!(
                e.body,
                Body::Creature(Creature::Wolf | Creature::Nautilus | Creature::ZombieNautilus)
                    | Body::Young(Creature::Wolf)
            ) && self
                .environment
                .angry
                .get(&e.id)
                .is_some_and(|&t| t > self.time);
            Some((subject, e.at, angry))
        } else if let Some(v) = boat {
            if !v.kind.boat() {
                return false;
            }
            Some((Subject::Boat(v.id), v.at, false))
        } else {
            None
        };

        if let Some((subject, position, angry)) = target {
            if attack {
                return false;
            }
            if sneak && carrying && !angry {
                if !self.would_cycle(subject, actor.owner) {
                    self.hand_off(owner, Anchor::Other(subject));
                }
                return true;
            }
            if let Some(i) = self.on_lead(subject) {
                // Feeding, milking and other item gestures still reach the animal.
                if !matches!(held, 0 | SHEARS | LEAD) {
                    return false;
                }
                self.leads[i].last = position;
                self.unclip(i, !creative);
                if held == SHEARS && !creative {
                    crate::use_tool(hand, self.time);
                }
                return true;
            }
            if held != LEAD || angry || !hand.is_some_and(|s| s.valid() && s.meta == 0) {
                return false;
            }
            if let Subject::Mob(id) = subject
                && let Some(swimmer) = self.glow_squids.get_mut(&id)
            {
                swimmer.wild = false;
            }
            self.leads.push(Link {
                subject,
                holder: owner,
                last: position,
                paid: !creative,
            });
            if let Some(index) = animal {
                self.open_shell(index);
            }
            if !creative {
                consume(hand);
            }
            actor.journal.use_item(LEAD);
            return true;
        }

        let loop_hit = knot_hit(&self.leads, eye, aim.direction, reach).map(|(p, _)| p);
        let Some(p) = loop_hit.or_else(|| aim.hit.map(|hit| hit.0)) else {
            return false;
        };
        if dist(knot(p), aim.feet) > 36. || !fence(at(w, p)) {
            return false;
        }
        let post = Anchor::Fence(p);
        let tied = self.leads.iter().any(|l| l.holder == post);
        if loop_hit.is_some() && (attack || held == SHEARS) {
            self.release_at(post, !creative);
            if !attack && !creative {
                crate::use_tool(hand, self.time);
            }
        } else if !attack && carrying {
            self.hand_off(owner, post);
        } else if !attack && tied {
            self.hand_off(post, owner);
        } else {
            return false;
        }
        true
    }

    /// Resolve both ends from one snapshot. A holder who has disconnected
    /// can return to their saved animals. A destroyed post is different.
    pub(super) fn lead_targets(
        &mut self,
        w: &mut World,
        players: &[wildlife::Observer],
    ) -> BTreeMap<u64, Point> {
        let mut targets = BTreeMap::new();
        if self.leads.is_empty() {
            return targets;
        }
        let mut positions = BTreeMap::new();
        for e in self.entities.iter().filter(|e| e.health > 0) {
            if let Some((who, _)) = endpoint(e) {
                positions.insert(who, e.at);
            }
        }
        for v in self.fleet.views().filter(|v| v.kind.boat()) {
            positions.insert(Subject::Boat(v.id), v.at);
        }

        for i in (0..self.leads.len()).rev() {
            let link = self.leads[i];
            let Some(&here) = positions.get(&link.subject) else {
                self.unclip(i, true);
                continue;
            };
            let goal = match link.holder {
                Anchor::Player(id) => {
                    let Some(player) = players.iter().find(|p| p.owner == id && p.active) else {
                        // Keep the last online anchor fixed while the owner is
                        // away. A visitor carrying food cannot move it each tick.
                        if let Subject::Mob(key) = link.subject {
                            targets.insert(key, link.last);
                        }
                        continue;
                    };
                    Some(player.feet)
                }
                Anchor::Other(subject) => positions.get(&subject).copied(),
                Anchor::Fence(p) => {
                    // Don't generate a distant column just to check its knot.
                    let block = w.loaded_block(p).or_else(|| w.edited_block(p));
                    if block.is_some_and(|b| !fence(b)) {
                        None
                    } else {
                        Some(knot(p))
                    }
                }
            };
            self.leads[i].last = here;
            let Some(goal) = goal.filter(|&end| dist(here, end) <= LENGTH * LENGTH) else {
                self.unclip(i, true);
                continue;
            };
            match link.subject {
                Subject::Mob(id) => {
                    targets.insert(id, goal);
                }
                Subject::Boat(id) => self.fleet.tow(id, goal),
            }
        }
        targets
    }

    /// Build geometry only for subjects in this viewer's snapshot. A client
    /// never needs to know another player's internal owner number.
    pub fn lead_views(
        &self,
        entities: &[Entity],
        viewer: &Explorer,
        feet: Point,
        others: impl IntoIterator<Item = (u64, Point)>,
    ) -> Vec<LeadView> {
        if self.leads.is_empty() {
            return vec![];
        }
        let ends: BTreeMap<_, _> = entities
            .iter()
            .filter(|e| e.health > 0)
            .filter_map(endpoint)
            .collect();
        let others: BTreeMap<_, _> = others.into_iter().collect();
        self.leads
            .iter()
            .filter_map(|l| {
                let from = *ends.get(&l.subject)?;
                let local = l.holder == Anchor::Player(viewer.owner);
                let to = match l.holder {
                    Anchor::Player(_) if local => lift(feet, 1.05),
                    Anchor::Player(id) => lift(*others.get(&id)?, 1.05),
                    Anchor::Other(id) => *ends.get(&id)?,
                    Anchor::Fence(p) => knot(p),
                };
                (dist(from, to) <= (LENGTH + 2.) * (LENGTH + 2.)).then_some(LeadView {
                    from,
                    to,
                    local,
                    knot: matches!(l.holder, Anchor::Fence(_)),
                })
            })
            .collect()
    }
}
