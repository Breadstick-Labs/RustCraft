//! Leads live in the dimension, separate from an animal's owner or rider.
//! A subject has at most one incoming link. Anchor changes never mint items.
use super::*;
mod flight;
use flight::Position;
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
    pub(super) fn check_records(&self, ids: crate::life::identity::Issued) -> std::io::Result<()> {
        if let Subject::Mob(id) = self.subject {
            ids.actor(id)?;
        }
        if let Some(id) = self.resident_holder() {
            ids.actor(id)?;
        }
        Ok(())
    }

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

#[test]
fn the_first_tame_changes_only_the_local_players_lead_anchor() {
    let mut life = Life::default();
    let anchors = [
        Anchor::Player(0),
        Anchor::Player(3),
        Anchor::Other(Subject::Mob(0)),
    ];
    for (i, holder) in anchors.into_iter().enumerate() {
        life.leads.push(Link {
            subject: Subject::Mob(i as u64 + 1),
            holder,
            last: [0.; 3],
            paid: true,
        });
    }
    life.assign_solo_owner(7);
    let holders: Vec<_> = life.leads.iter().map(|l| l.holder).collect();
    assert_eq!(holders, [Anchor::Player(7), anchors[1], anchors[2]]);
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
pub(super) fn knot_hit(
    links: &[Link],
    eye: Point,
    direction: Point,
    reach: f32,
) -> Option<(Cell, f32)> {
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

fn neck(e: &Actor) -> Option<(Subject, Point)> {
    use Creature::*;
    let (kind, scale) = match e.body {
        Body::Creature(k) => (k, 1.),
        Body::Young(k) if k.horse_mount() => (k, 1.),
        Body::Young(GlowSquid) => (GlowSquid, 0.625),
        Body::Young(Bee) => (Bee, 0.5),
        Body::Young(k) => (k, 0.58),

        Body::Vehicle(
            VehicleKind::Boat | VehicleKind::WoodBoat(_) | VehicleKind::ChestBoat(_),
            _,
        ) => {
            return Some((Subject::Boat(e.id), lift(e.at, 0.32)));
        }
        _ => return None,
    };
    let height = match kind {
        HappyGhast => 0.,
        Chicken => 0.48,
        Wolf | Pig | Squid => 0.74,
        Frog if matches!(e.body, Body::Young(_)) => return None,
        Cat | Ocelot | Fox | Parrot | Allay | Axolotl | Frog | Sniffer | Dolphin | Nautilus
        | ZombieNautilus | Armadillo | Goat | Camel | CamelHusk => {
            let height = kind.species().dimensions(matches!(e.body, Body::Young(_)))[1];
            return Some((Subject::Mob(e.id), lift(e.at, height * 0.825)));
        }
        GlowSquid => 0.55,
        Bee => 0.25,
        SulfurCube if e.form.swallowed().is_some() => 0.49,
        Cow | Sheep | Mooshroom => 1.12,
        k if k.horse_mount() => k.species().dimensions(matches!(e.body, Body::Young(_)))[1] * 0.825,
        SnowGolem => 1.45,
        _ => return None,
    };
    Some((Subject::Mob(e.id), lift(e.at, height * scale)))
}

// A trader can hold the ropes of its escorts. It cannot be roped.
fn endpoint(e: &Actor) -> Option<(Subject, Point)> {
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

    /// A dispenser cuts both sides of a carrier before trying its coat.
    /// An offline player's last anchor can be far from the actual snip.
    pub(super) fn shear_resident_leads(&mut self, id: u64, at: Point) -> bool {
        if let Some(i) = self.on_lead(Subject::Mob(id)) {
            self.leads[i].last = at;
        } else if !self
            .leads
            .iter()
            .any(|link| link.resident_holder() == Some(id))
        {
            return false;
        }
        self.unclip_resident(id);
        true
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

    pub(super) fn assign_solo_leads(&mut self, owner: u64) {
        self.hand_off(Anchor::Player(0), Anchor::Player(owner));
    }

    fn hand_off(&mut self, from: Anchor, to: Anchor) {
        for link in &mut self.leads {
            if link.holder == from {
                link.holder = to;
            }
        }
    }

    // Each subject has just one incoming lead. The last animal in this
    // chain is the only one in a player's hand that could close a cycle.
    fn chain_end(&self, mut at: Subject) -> Option<Subject> {
        for _ in 0..=self.leads.len() {
            let Some(Anchor::Other(next)) = self.on_lead(at).map(|i| self.leads[i].holder) else {
                return Some(at);
            };
            at = next;
        }
        None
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
        let creative = actor.mode == crate::progress::Mode::Creative;
        let owner = Anchor::Player(actor.owner);
        let hand = actor.held_mut(aim.slot);
        let held = hand.map_or(0, |s| s.id);
        if self.leads.is_empty() && (attack || held != LEAD) {
            return false;
        }
        let carrying = self.leads.iter().any(|l| l.holder == owner);
        let sneak = player.is_some_and(|p| p.sneaking);
        let animal = self.animal_target(w, aim, player);
        let (eye, reach) = mechanisms::craft_ray(w, aim, player);
        let boat = self
            .fleet
            .target_except(eye, aim.direction, reach.min(4.), ticket);
        let target = if let Some(index) = animal {
            let e = &self.entities[index];
            if matches!(
                e.body,
                Body::Creature(
                    Creature::Nautilus
                        | Creature::ZombieNautilus
                        | Creature::ZombieHorse
                        | Creature::CamelHusk
                ) | Body::Young(Creature::Nautilus)
            ) {
                // Lead gestures can finish here before reaching mount care.
                if !attack && hand.is_none_or(|stack| stack.valid()) {
                    self.wild_since.remove(&e.id);
                }
                if self.in_jockey_pair(e.id) && !self.leashable_seat(e) {
                    return false;
                }
            }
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
            let angry = angry
                || self
                    .brains
                    .get(&e.id)
                    .is_some_and(|brain| brain.nautilus_aggravated());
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
                let Some(end) = self.chain_end(subject) else {
                    return true;
                };
                match animal.map(|i| &self.entities[i].body) {
                    Some(Body::Young(Creature::HappyGhast)) if held != SHEARS => return false,
                    Some(Body::Young(Creature::HappyGhast)) => {}
                    Some(Body::Creature(Creature::HappyGhast)) => {
                        let positions = self.lead_positions();
                        let Some(&there) = positions.get(&subject) else {
                            return false;
                        };
                        let mut moved = false;
                        for link in &mut self.leads {
                            if link.holder == owner
                                && link.subject != end
                                && positions
                                    .get(&link.subject)
                                    .is_some_and(|here| here.reaches(there))
                            {
                                link.holder = Anchor::Other(subject);
                                moved = true;
                            }
                        }
                        if moved || held != SHEARS {
                            return true;
                        }
                    }
                    _ => {
                        if self
                            .on_lead(end)
                            .is_none_or(|i| self.leads[i].holder != owner)
                        {
                            self.hand_off(owner, Anchor::Other(subject));
                        }
                        return true;
                    }
                }
            }
            // One snip removes every rope on the carrier before accounting for
            // its harness. Each paid link is still returned exactly once.
            if held == SHEARS
                && animal.is_some_and(|i| {
                    matches!(self.entities[i].body, Body::Creature(Creature::HappyGhast))
                })
                && self
                    .leads
                    .iter()
                    .any(|link| link.holder == Anchor::Other(subject))
            {
                self.release_at(Anchor::Other(subject), !creative);
                if let Some(i) = self.on_lead(subject) {
                    self.leads[i].last = position;
                    self.unclip(i, !creative);
                }
                if !creative {
                    crate::use_tool(hand, self.time);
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
            if let Some(index) = animal
                && matches!(self.entities[index].body, Body::Creature(Creature::Frog))
            {
                actor.criterion(
                    crate::progress::Goal::LeashFrogs,
                    self.entities[index].form.coat(),
                );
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

    /// Resolve lift before the fleet moves. Seat tickets survive a save even
    /// when no steering input has arrived from the player this tick.
    pub(super) fn prepare_boats(&mut self, w: &World) {
        if self.fleet.views().next().is_none() {
            return;
        }
        let lost: Vec<_> = self
            .fleet
            .views()
            .filter(|v| v.kind.boat() && v.at[1] < (w.min_y() - 64) as f32)
            .map(|v| v.id)
            .collect();
        for id in lost {
            for (id, meta, count) in self.fleet.break_vehicle(id) {
                self.discard_home(Stack { id, meta, count });
            }
        }
        for link in &self.leads {
            let (Subject::Boat(id), Some(holder)) = (link.subject, link.resident_holder()) else {
                continue;
            };
            let Some(ghast) = self.entities.iter().find(|e| {
                e.id == holder
                    && e.health > 0
                    && matches!(e.body, Body::Creature(Creature::HappyGhast))
            }) else {
                continue;
            };
            let goal = Position::mob(ghast);
            self.fleet.suspend(
                id,
                goal.feet,
                |at| Position::new(at, 0.32).reaches(goal),
                |ticket| self.passengers.values().any(|&t| t == ticket),
            );
        }
    }

    fn lead_positions(&self) -> BTreeMap<Subject, Position> {
        let mut positions = BTreeMap::new();
        for e in self.entities.iter().filter(|e| e.health > 0) {
            if let Some((who, _)) = endpoint(e) {
                positions.insert(who, Position::mob(e));
            }
        }
        for v in self.fleet.views().filter(|v| v.kind.boat()) {
            positions.insert(Subject::Boat(v.id), Position::new(v.at, 0.32));
        }
        positions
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
        let positions = self.lead_positions();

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
                    Some(Position::new(player.feet, 0.9))
                }
                Anchor::Other(subject) => positions.get(&subject).copied(),
                Anchor::Fence(p) => {
                    // Don't generate a distant column just to check its knot.
                    let block = w.loaded_block(p).or_else(|| w.edited_block(p));
                    if block.is_some_and(|b| !fence(b)) {
                        None
                    } else {
                        Some(Position::new(knot(p), 0.))
                    }
                }
            };
            self.leads[i].last = here.feet;
            let Some(goal) = goal.filter(|&end| here.reaches(end)) else {
                self.unclip(i, true);
                continue;
            };
            match link.subject {
                Subject::Mob(id) => {
                    targets.insert(id, goal.feet);
                }
                Subject::Boat(id) => self.fleet.tow(id, goal.feet),
            }
        }
        targets
    }

    /// Build geometry only for subjects in this viewer's snapshot. A client
    /// never needs to know another player's internal owner number.
    pub fn lead_views(
        &self,
        entities: &[crate::life::ActorView],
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
            .filter_map(|e| endpoint(e).map(|(id, point)| (id, (point, e))))
            .collect();
        let others: BTreeMap<_, _> = others.into_iter().collect();
        let mut lines = Vec::new();
        for link in &self.leads {
            if lines.len() == Self::VIEW_LIMIT {
                break;
            }
            let Some(&(from, subject)) = ends.get(&link.subject) else {
                continue;
            };
            // A ghast's tether anchors at its feet, two blocks below the center.
            let mut limit = if matches!(
                subject.body,
                Body::Creature(Creature::HappyGhast) | Body::Young(Creature::HappyGhast)
            ) {
                flight::VIEW_LENGTH
            } else {
                LENGTH + 2.
            };
            let local = link.holder == Anchor::Player(viewer.owner);
            let to = match link.holder {
                Anchor::Player(_) if local => lift(feet, 1.05),
                Anchor::Player(id) => {
                    let Some(&at) = others.get(&id) else {
                        continue;
                    };
                    lift(at, 1.05)
                }
                Anchor::Other(id) => {
                    let Some(&(to, holder)) = ends.get(&id) else {
                        continue;
                    };
                    if matches!(holder.body, Body::Creature(Creature::HappyGhast)) {
                        limit = flight::VIEW_LENGTH;
                        if let Some(corners) = flight::lines(subject, to) {
                            // The four straps are one attachment. Never crop a single corner.
                            if lines.len() + corners.len() <= Self::VIEW_LIMIT
                                && corners.iter().all(|l| dist(l.from, l.to) <= limit * limit)
                            {
                                lines.extend(corners);
                            }
                            continue;
                        }
                    }
                    to
                }
                Anchor::Fence(p) => knot(p),
            };
            if dist(from, to) <= limit * limit {
                lines.push(LeadView {
                    from,
                    to,
                    local,
                    knot: matches!(link.holder, Anchor::Fence(_)),
                });
            }
        }
        lines
    }
}
