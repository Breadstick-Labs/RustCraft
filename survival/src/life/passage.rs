//! Bound instruments and dimension-specific travel.
mod gates;
use super::{
    Aim, Block, Cell, Explorer, Feedback, Life, Outcome, Point, Stack, World, at, consume,
};
use crate::{
    progress::Mode,
    travel::{Dimension, Travel},
};
pub(super) use gates::{Route, routes};
use rustcraft_voxel::player::standing_on;

// Two signed 25-bit horizontal coordinates, nine bits for -64..320,
// then a dimension tag. Zero is a compass that lost its lodestone.
impl Stack {
    pub(crate) fn bind_lodestone([x, y, z]: Cell, dimension: Dimension) -> Option<Self> {
        if x.unsigned_abs() >= 16_000_000
            || z.unsigned_abs() >= 16_000_000
            || !(-64..320).contains(&y)
        {
            return None;
        }
        let tag = match dimension {
            Dimension::Overworld => 1,
            Dimension::Nether => 2,
            Dimension::End => 3,
        };
        let encode = |n: i32| (n + 16_000_000) as u64;
        Some(Self {
            id: 692,
            meta: (encode(x) << 36) | (encode(z) << 11) | (((y + 64) as u64) << 2) | tag,
            count: 1,
        })
    }

    pub(crate) fn lodestone_binding(self) -> Option<(Cell, Dimension)> {
        if self.id != 692 || self.meta >> 61 != 0 {
            return None;
        }
        let dimension = match self.meta & 3 {
            1 => Dimension::Overworld,
            2 => Dimension::Nether,
            3 => Dimension::End,
            _ => return None,
        };
        let decode = |n: u64| (n & 0x1ff_ffff) as i32 - 16_000_000;
        let p = [
            decode(self.meta >> 36),
            ((self.meta >> 2) & 511) as i32 - 64,
            decode(self.meta >> 11),
        ];
        Self::bind_lodestone(p, dimension)?;
        Some((p, dimension))
    }

    /// Remote clients may not have received the target column yet. The
    /// authority invalidates carried bindings as soon as it sees a removal.
    pub fn lodestone_target(self, world: &World) -> Option<Cell> {
        let (p, dimension) = self.lodestone_binding()?;
        (dimension == Dimension::of(world)
            && world.contains_y(p[1])
            && world
                .loaded_block(p)
                .or_else(|| world.edited_block(p))
                .is_none_or(|b| b == Block::Lodestone))
        .then_some(p)
    }
}

impl Explorer {
    pub(super) fn check_lodestones(&mut self, world: &World) {
        let items = &mut self.pack.items;
        for stack in items
            .belt
            .iter_mut()
            .chain(&mut items.bag)
            .chain([&mut self.gear.offhand])
            .flatten()
        {
            if stack.id == 692
                && let Some((p, dimension)) = stack.lodestone_binding()
                && dimension == Dimension::of(world)
                && world.edited_block(p) != Some(Block::Lodestone)
            {
                // Only placed lodestones exist. Checking the edit overlay
                // works outside streaming range without generating terrain.
                stack.meta = 0;
            }
        }
    }

    /// Resolve only after the source tick, against the live destination
    /// layer. This must immediately precede arrive, which spends the charge.
    pub fn resolve_anchor(&mut self, travel: &mut Travel, nether: Option<&mut World>) {
        if !travel.return_home || self.anchor.is_none() {
            return;
        }
        self.bed = None;
        travel.dest = if nether.and_then(|w| self.anchor_exit(w)).is_some() {
            Dimension::Nether
        } else {
            self.anchor = None;
            self.journey.missing_anchor = true;
            Dimension::Overworld
        };
        self.journey.dimension = travel.dest;
    }

    fn anchor_exit(&self, w: &mut World) -> Option<(Cell, u8, Point)> {
        let p @ [x, y, z] = self.anchor?;
        if !w.generator().is_nether()
            || !w.contains_y(y)
            || x.unsigned_abs() >= 16_000_000
            || z.unsigned_abs() >= 16_000_000
        {
            return None;
        }
        let charges = at(w, p).anchor_charges().filter(|&n| n > 0)?;
        // Walk clockwise from north. Try the two lower positions in
        // each column before moving to the next, then the upper ring.
        const RING: [[i32; 2]; 8] = [
            [0, -1],
            [1, -1],
            [1, 0],
            [1, 1],
            [0, 1],
            [-1, 1],
            [-1, 0],
            [-1, -1],
        ];
        let floors = RING
            .into_iter()
            .flat_map(|[dx, dz]| [[x + dx, y - 1, z + dz], [x + dx, y - 2, z + dz]])
            .chain(RING.map(|[dx, dz]| [x + dx, y, z + dz]))
            .chain([p]);
        for floor in floors {
            if let Some(exit) = standing_on(w, floor)
                && exit[1] + 1.8 <= w.max_y() as f32
            {
                return Some((p, charges, exit));
            }
        }
        None
    }
}

impl Life {
    pub(crate) fn spawn_at_anchor(
        &mut self,
        w: &mut World,
        actor: &Explorer,
        spend: bool,
    ) -> Option<Point> {
        let (p, charges, exit) = actor.anchor_exit(w)?;
        if spend && !self.change(w, p, Block::respawn_anchor(charges - 1)?) {
            return None;
        }
        Some(exit)
    }

    pub(super) fn charge_anchor(&mut self, w: &mut World, p: Cell) -> bool {
        if let Some(n) = at(w, p).anchor_charges()
            && let Some(next) = Block::respawn_anchor(n + 1)
        {
            self.change(w, p, next)
        } else {
            false
        }
    }

    pub(super) fn use_passage(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        p: Cell,
    ) -> Option<Outcome> {
        let b = at(w, p);
        let held = actor.held(aim.slot);
        let mut out = Outcome::default();
        if b == Block::Lodestone && held.is_some_and(|s| matches!(s.id, 345 | 692) && s.valid()) {
            let bound = Stack::bind_lodestone(p, Dimension::of(w))?;
            if actor.mode != Mode::Creative {
                consume(actor.held_mut(aim.slot));
            }
            if actor.held(aim.slot).is_none() {
                *actor.held_mut(aim.slot) = Some(bound);
            } else if let Some(rest) = actor.pack.items.insert(bound) {
                self.drop_stack(aim.feet, rest);
            }
            actor.achieve(crate::progress::Goal::Lodestone);
            return Some(out);
        }
        if b.launch_id() == 26 && !b.is_straw_bed() && !w.generator().is_overworld() {
            let Some((center, _)) = super::rest::halves(w, p) else {
                return Some(out);
            };
            if self.change(w, p, Block::Air) {
                out.impulses = self.respawn_blast(w, actor, aim.feet, center);
                out.changed = Some(p);
            }
            return Some(out);
        }
        let charges = b.anchor_charges()?;
        if held.is_some_and(|s| s.id == 89 && s.meta == 0 && s.count > 0)
            && self.charge_anchor(w, p)
        {
            if actor.mode != Mode::Creative {
                consume(actor.held_mut(aim.slot));
            }
            if charges == 3 {
                actor.achieve(crate::progress::Goal::Anchor);
            }
            out.changed = Some(p);
        } else if charges == 0 {
            return None;
        } else if w.generator().is_nether() {
            actor.bed = None;
            actor.anchor = Some(p);
            actor.interaction.tell(Feedback::AnchorSet, self.time);
        } else if self.change(w, p, Block::Air) {
            out.impulses = self.respawn_blast(w, actor, aim.feet, p);
            out.changed = Some(p);
        }
        Some(out)
    }

    /// Beds and charged anchors explode after removing the respawn block.
    fn respawn_blast(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        feet: Point,
        p: Cell,
    ) -> Vec<super::BlastImpulse> {
        let start = self.blasts.len();
        let blast = self.machines.detonate(w, p, 5, self.time);
        let debris = blast.broken.keys().copied().collect::<Vec<_>>();
        self.apply_blast_from(w, blast, super::mechanisms::BlastSource::BlockOrMob);
        self.action_blasts += 1;
        let impulses = self.action_damage(w, actor, feet, start);
        for q @ [x, y, z] in std::iter::once(p).chain(debris) {
            if (p == q
                || crate::environment::mix(
                    w.seed()
                        ^ self.time
                        ^ x as u64
                        ^ (z as u64).rotate_left(17)
                        ^ (y as u64).rotate_left(32),
                )
                .is_multiple_of(3))
                && at(w, q) == Block::Air
                && at(w, [x, y - 1, z]).is_solid()
            {
                self.change(w, q, Block::Fire);
            }
        }
        impulses
    }

    /// Player-triggered bursts happen after the shared contact phase.
    pub fn action_damage(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        feet: Point,
        start: usize,
    ) -> Vec<super::BlastImpulse> {
        let mut impulses = Vec::new();
        if actor.vitals.health != 0
            && let Some((damage, attacker)) = self
                .blasts
                .iter()
                .enumerate()
                .skip(start)
                .map(|(i, blast)| {
                    let attacker = self.blast_attacks.get(&i).copied();
                    let damage = actor.blast_hit(
                        self.time,
                        self.rules.difficulty,
                        w,
                        feet,
                        (blast, attacker),
                        |impulse| impulses.push(impulse),
                    );
                    (damage, attacker)
                })
                .max_by_key(|(damage, _)| *damage)
            && damage > 0
        {
            if actor.apply_hit(damage, 3, true)
                && let Some(hit) = attacker
            {
                actor.attacked_by(hit.source());
                hit.record(&mut self.flowers.rose_players, actor.owner, self.time);
            }
            self.finish_rescue(actor);
            actor.vitals.fatal(crate::vitals::FatalHit::Blast);
            if actor.vitals.health == 0 {
                self.drop_on_death(actor, feet);
            }
        }
        impulses
    }
}
