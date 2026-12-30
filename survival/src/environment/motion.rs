//! Loose blocks leave the terrain once and only write back on landing.
//! Store fractional progress with the world so a checkpoint can't lose a column.
use super::*;
use rustcraft_voxel::{machines::Machines, player};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Falling {
    origin: Cell,
    #[serde(with = "falling_id")]
    id: u16,
    #[serde(default)]
    variant: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spike_length: Option<u16>,
    bottom: f32,
    speed: f32,
    // A water crossing silences the landing even after the block leaves the water.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    touched_water: bool,
}

// An airborne block lives outside the terrain patches. Tag its material
// like inventory cargo so an older save reader cannot drop it silently.
// Preserve the numeric ID for legacy falling blocks and binary frames.
mod falling_id {
    use crate::Stack;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(id: &u16, ser: S) -> Result<S::Ok, S::Error> {
        if ser.is_human_readable()
            && matches!(
                *id,
                163 | 4249 | 4252 | 4388 | 4296..=4298 | 4335 | 4336 | 4379
            )
        {
            Stack::one(*id).serialize(ser)
        } else {
            id.serialize(ser)
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<u16, D::Error> {
        if !de.is_human_readable() {
            return u16::deserialize(de);
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Original(u16),
            Material(Stack),
        }
        match Stored::deserialize(de)? {
            Stored::Original(id)
                if !matches!(id, 4249 | 4252 | 4388 | 4296..=4298 | 4335 | 4336 | 4379)
                    && !Stack::one(id).is_quarry() =>
            {
                Ok(id)
            }
            Stored::Material(stack)
                if matches!(
                    stack.id,
                    163 | 4249 | 4252 | 4388 | 4296..=4298 | 4335 | 4336 | 4379
                ) && stack == Stack::one(stack.id) =>
            {
                Ok(stack.id)
            }
            _ => Err(serde::de::Error::custom("Invalid falling material")),
        }
    }
}

pub(super) fn deserialize_falls<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<Falling>, D::Error> {
    let falling = Vec::<Falling>::deserialize(d)?;
    for f in &falling {
        let stack = f.stack();
        if (matches!(f.id, 4296..=4298) && f.variant > 3)
            || !stack.valid()
            || !match f.spike_length {
                Some(length) => {
                    matches!(stack.id, 4249 | 4252 | 4388)
                        && stack == Stack::one(stack.id)
                        && (1..=384).contains(&length)
                }
                None => {
                    stack == Stack::one(4379) || crate::placement::block(stack).is_some_and(loose)
                }
            }
        {
            return Err(serde::de::Error::custom("Expected a loose block"));
        }
    }
    Ok(falling)
}

impl Falling {
    fn stack(&self) -> Stack {
        Stack {
            meta: if matches!(self.id, 4296..=4298) {
                0
            } else {
                u64::from(self.variant)
            },
            ..Stack::one(self.id)
        }
    }
}

pub(super) fn loose(b: Block) -> bool {
    matches!(
        b,
        Block::Sand | Block::RedSand | Block::Gravel | Block::DragonEgg
    ) || matches!(b.launch_id(), 252 | 4296..=4298 | 4335 | 4336)
}

fn unsupported(b: Block) -> bool {
    b.is_fluid()
        || matches!(
            b.launch_id(),
            0 | 50 | 51 | 75 | 76 | 171 | 4233 | 4390..=4393
        )
}

// Powder can also settle in soft, replaceable cells such as a grass tuft.
// Keep the older launch materials' existing support rules.
pub(super) fn falls_through(id: u16, b: Block) -> bool {
    unsupported(b) || (matches!(id, 252 | 4296..=4298) && crate::placement::replaceable(b))
}

pub(super) fn nearby(players: &[Point], p: Cell) -> bool {
    players
        .iter()
        .any(|pos| (p[0] as f32 - pos[0]).abs() < 144. && (p[2] as f32 - pos[2]).abs() < 144.)
}

impl Environment {
    pub(crate) fn unsupported_loose(w: &mut World, p: Cell, b: Block) -> bool {
        loose(b) && p[1] > w.min_y() && falls_through(b.launch_id(), get(w, add(p, [0, -1, 0])))
    }

    /// Powder above water must fall into it. Only sides and the top can
    /// wet a stationary block without displacing the water itself.
    pub(crate) fn beside_water(w: &mut World, p: Cell, b: Block) -> Option<Block> {
        let hardened = b.hardened()?;
        SIDES
            .into_iter()
            .chain([[0, 1, 0]])
            .any(|d| get(w, add(p, d)).water_material().is_water())
            .then_some(hardened)
    }

    /// A stroke can shift a block over air or retract the head beneath it.
    /// Save that support check even if the frame changes haven't been drained.
    pub(crate) fn wake_shifted(&mut self, w: &mut World, t: u64, machines: &Machines) {
        for p in machines.changed_cells() {
            let Some(block) = w.edited_block(p) else {
                continue;
            };
            // A quick pull must leave the same delay as a direct edit.
            let rail_or_coral = rustcraft_voxel::vehicles::rail(block) || block.coral().is_some();
            if fluids::blocks_incoming_water(block) {
                self.water.cancel(p);
            }
            // A moved rail can lose its floor before the caller drains
            // machine changes. Store the check in the saved update queue.
            if block.spike_profile().is_some()
                || block.scaffolding().is_some()
                || loose(block)
                || rail_or_coral
                || (block.launch_id() == 171 && get(w, add(p, [0, -1, 0])) == Block::Air)
            {
                self.pending.schedule(t + 1, p);
            } else if unsupported(block) || crate::placement::replaceable(block) {
                let above = add(p, [0, 1, 0]);
                let supported = get(w, above);
                if loose(supported) || supported.scaffolding().is_some() {
                    self.pending.schedule(t + 1, above);
                }
            }
        }
    }

    /// A saved position can be buried while the visitor is offline. Prefer
    /// solid footing nearby. Only climb a continuous loose column or grown tree.
    pub(crate) fn clear_landing(w: &mut World, avatar: &mut player::Player) -> bool {
        use rustcraft_voxel::machines::PressureBody;
        let can_bury = |b: Block| loose(b) || b.launch_id() == 251;
        let tree = |b: Block| matches!(b.launch_id(), 17 | 151..=153) || b.natural_leaves();
        let Some((hit, block)) = avatar.occupied_cells().find_map(|p| {
            let b = w.edited_block(p)?;
            let dry_plot =
                b == Block::Dirt && (avatar.feet[1] - p[1] as f32 - 15. / 16.).abs() < 0.0001;
            (can_bury(b)
                || (dry_plot
                    || tree(b)
                    || matches!(b, Block::Melon | Block::Pumpkin | Block::Cactus))
                    && PressureBody::Player.intersects(avatar.feet, p, b))
            .then_some((p, b))
        }) else {
            return false;
        };
        let [x, y, z] = avatar.feet.map(|v| v.floor() as i32);
        // A visitor on last night's cactus tip may need a step down.
        for level in [y - 1, y]
            .into_iter()
            .chain((block == Block::Cactus).then_some(y - 2))
        {
            for d in std::iter::once([0; 3]).chain(SIDES) {
                if let Some(feet) = player::standing_on(w, add([x, level, z], d))
                    && (feet[1] - avatar.feet[1]).abs() <= 1.
                {
                    avatar.relocate(feet);
                    return true;
                }
            }
        }
        for level in hit[1]..w.max_y() {
            let p = [hit[0], level, hit[2]];
            let Some(material) = w.edited_block(p) else {
                break;
            };
            if can_bury(block) {
                if !can_bury(material) {
                    break;
                }
            } else if !tree(block) || !tree(material) || level - hit[1] > 7 {
                break;
            } else if !material.natural_leaves() {
                continue;
            }
            if let Some(feet) = player::standing_on(w, p) {
                avatar.relocate(feet);
                return true;
            }
        }
        false
    }

    pub(crate) fn falling_blocks(&self) -> impl Iterator<Item = (Point, Stack, u16)> + '_ {
        self.falling.iter().map(|f| {
            let [x, _, z] = f.origin;
            let descent = (f.speed / 0.98 * 1024.).round() as u16;
            (
                [x as f32 + 0.5, f.bottom + 0.5, z as f32 + 0.5],
                f.stack(),
                descent,
            )
        })
    }

    pub(super) fn falling_scaffold(&mut self, origin: Cell) {
        self.falling.push(Falling {
            origin,
            id: Block::Scaffolding.launch_id(),
            variant: 0,
            spike_length: None,
            bottom: origin[1] as f32,
            speed: 0.,
            touched_water: false,
        });
    }

    pub(super) fn falling_spike(&mut self, origin: Cell, id: u16, length: u16) {
        self.falling.push(Falling {
            origin,
            id,
            variant: 0,
            spike_length: Some(length),
            bottom: origin[1] as f32,
            speed: 0.,
            touched_water: false,
        });
    }

    // Capture the support before the falling block places itself or breaks.
    fn record_landing(&mut self, f: &Falling, at: Cell, support: Block) {
        if at[1] < f.origin[1]
            && !f.touched_water
            && support.is_solid()
            && !support.dampens_vibrations()
        {
            self.falling_landings.push(at);
        }
    }

    pub(super) fn tick_gravity(&mut self, w: &mut World, t: u64, players: &[Point]) {
        self.anvil_impacts.clear();
        self.falling_landings.clear();
        for _ in 0..96 {
            let Some(p) = self.gravity.pop(t) else { break };
            if !nearby(players, p) {
                self.gravity.schedule(t + 100, p);
                continue;
            }
            let b = get(w, p);
            if let Some(solid) = Self::beside_water(w, p, b) {
                self.set(w, t, p, solid);
                continue;
            }
            if Self::unsupported_loose(w, p, b) && self.set(w, t, p, Block::Air) {
                // Removing the bottom block wakes the next *supported* layer.
                // It must see the gap for a full update before it, too, falls.
                self.falling.push(Falling {
                    origin: p,
                    id: b.launch_id(),
                    variant: b
                        .workshop_pose()
                        .map_or_else(|| b.variant(), |(_, turn)| turn),
                    spike_length: None,
                    bottom: p[1] as f32,
                    speed: 0.,
                    touched_water: false,
                });
            }
        }
        // A lower block landing this tick becomes support for those behind it.
        let mut falling = std::mem::take(&mut self.falling);
        falling.sort_by(|a, b| a.bottom.total_cmp(&b.bottom));
        falling.retain_mut(|f| {
            if !nearby(players, f.origin) {
                return true;
            }
            let [x, _, z] = f.origin;
            f.speed += 0.04;
            let next = (f.bottom - f.speed).max(w.min_y() as f32);
            f.speed *= 0.98;
            // Sweep every crossed cell. Tall drops can exceed one block/tick.
            for y in (next.floor() as i32..=f.bottom.floor() as i32).rev() {
                let material = w.get(x, y, z);
                // A spike hits the exposed water above a lower slab. The
                // full top of a waterlogged upper slab stays dry.
                f.touched_water |= material.is_water()
                    || (material.is_lower_slab() && material.is_waterlogged());
                if let Some(length) = f.spike_length {
                    if material.is_solid() || (y == w.min_y() && next == w.min_y() as f32) {
                        let landing = y + i32::from(material.is_solid());
                        let cell = [x, landing, z];
                        self.record_landing(f, cell, material);
                        let distance = f.origin[1] - landing;
                        let scale = if f.id == 4249 { 2 } else { i32::from(length.max(6)) };
                        let damage = (scale * (distance - 1)).clamp(0, 40) as u8;
                        if damage > 0 {
                            self.spike_impacts.push((cell, damage));
                        }
                        self.detached.push((cell, f.stack()));
                        return false;
                    }
                    continue;
                }
                // A resting block can sit on a torch. A falling one can
                // pass a wall torch with air immediately below its cell.
                if matches!(material.launch_id(), 223 | 4176)
                    && y > w.min_y()
                    && w.get(x, y - 1, z) == Block::Air
                {
                    continue;
                }
                if material.is_lower_slab()
                    || material.turtle_eggs().is_some()
                    || matches!(
                        material.launch_id(),
                        50 | 75 | 76 | 92 | 171 | 223 | 249 | 4174..=4176 | 4179..=4186 | 4200..=4216
                    )
                    || material.end_rod_facing().is_some_and(|f| f[1] == 0)
                {
                    // The bottom of the body reaches into a partial block.
                    if !material.is_waterlogged() {
                        self.record_landing(f, [x, y, z], material);
                    }
                    if !matches!(f.id, 4335 | 4336) {
                        self.detached.push(([x, y, z], f.stack()));
                    }
                    return false;
                }
                // Only entering water stops a falling powder block. It
                // can pass entirely dry beside a waterfall.
                let supported = !falls_through(f.id, material);
                if supported
                    || (f.id == 252 && material.is_water())
                    || (y == w.min_y() && next == w.min_y() as f32)
                {
                    let p = [x, y + i32::from(supported), z];
                    self.record_landing(f, p, material);
                    // Fragile sediment loses its contents on takeoff and
                    // shatters on impact, including obstructed landings.
                    if matches!(f.id, 4335 | 4336) {
                        return false;
                    }
                    let mut block = Block::from_item(f.id, f.stack().meta).filter(|&b| loose(b));
                    let landing = get(w, p);
                    if f.id == 4379 {
                        let frame = crate::placement::scaffold_state(w, p, landing.is_water_source());
                        if !matches!(frame.scaffolding(), Some((7, _, _))) {
                            block = Some(frame);
                        }
                    }
                    if let Some(anvil) = block.filter(|b| b.is_anvil()) {
                        let mut landed = anvil.with_workshop_pose(0, f.variant);
                        let distance = f.origin[1].saturating_sub(p[1]);
                        if distance > 1 && crate::placement::replaceable(landing) {
                            self.anvil_impacts
                                .push((p, 2 * (distance.min(21) - 1) as u8));
                            let roll =
                                mix(w.seed() ^ t ^ mix(x as u64) ^ mix(z as u64).rotate_left(17));
                            if roll % 20 < distance as u64 {
                                landed = landed.worn_anvil();
                                if landed == Block::Air {
                                    return false;
                                }
                                f.id = landed.launch_id();
                            }
                        }
                        block = Some(landed);
                    }
                    // Only the final write occupies terrain. A visitor can
                    // still get out of the way during the descent.
                    if p[1] >= w.max_y()
                        || !crate::placement::replaceable(landing)
                        || f.id != 4379 && players
                            .iter()
                            .any(|&feet| player::occupied_cells(feet).any(|q| q == p))
                        || !block.is_some_and(|b| self.set(w, t, p, b))
                    {
                        // A player can fill two cells while this body is in
                        // flight. Keep the item outside the new obstruction.
                        let outlet = if landing.is_solid() {
                            Machines::drop_outlet(w, p, [0, 1, 0]).unwrap_or(p)
                        } else {
                            p
                        };
                        self.detached.push((outlet, f.stack()));
                    }
                    return false;
                }
            }
            f.bottom = next;
            true
        });
        self.falling = falling;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dry_falling_block_signals_once_on_stone_and_never_on_wool() {
        let sensor = [12, 111, -16];
        for floor in [Block::Stone, Block::RedWool, Block::UpperWhiteWoolSlab] {
            let mut w = World::new(761);
            let mut life = crate::life::Life::default();
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            for y in 111..116 {
                w.set(15, y, -16, Block::Air);
            }
            w.set(12, 110, -16, Block::Stone);
            w.set(12, 111, -16, Block::SculkSensor);
            w.set(15, 110, -16, floor);
            w.set(15, 116, -16, Block::Sand);
            life.environment.gravity.schedule(1, [15, 116, -16]);
            let mut landed = None;
            for tick in 1..=60 {
                life.tick(&mut w, &[[13.5, 111., -14.5]]);
                if tick == 5 {
                    // A dry checkpoint retains the original falling block shape.
                    let save = serde_json::to_value(&life.environment).unwrap();
                    let falling = save["falling"][0].as_object().unwrap();
                    assert!(!falling.contains_key("touched_water"));
                    life.environment = serde_json::from_value(save).unwrap();
                }
                if w.get(15, 111, -16) == Block::Sand {
                    landed.get_or_insert(tick);
                }
                // The pulse travels three blocks before the sensor's 30 active ticks.
                let active =
                    floor == Block::Stone && landed.is_some_and(|t| (3..33).contains(&(tick - t)));
                assert_eq!(
                    life.machines.sculk_frequency(sensor),
                    if active { 2 } else { 0 },
                    "{floor:?}, tick {tick}"
                );
            }
            assert!(landed.is_some());
        }
    }

    #[test]
    fn falling_dripstone_only_sounds_on_a_dry_slab_top() {
        for (support, pulses) in [
            (Block::Slab, 1),
            (Block::WetSlab, 0),
            (Block::WetUpperSlab, 1),
        ] {
            let mut w = World::new(761);
            let mut env = Environment::default();
            w.set(15, 110, -16, support);
            for y in 111..=116 {
                w.set(15, y, -16, Block::Air);
            }
            env.falling_spike([15, 116, -16], 4252, 1);
            let mut heard = 0;
            for t in 1..=30 {
                env.tick_gravity(&mut w, t, &[[13.5, 111., -14.5]]);
                heard += env.falling_landings.len();
            }
            assert!(env.falling.is_empty());
            assert_eq!(heard, pulses, "{support:?}");
        }
    }

    #[test]
    fn gravel_stays_quiet_after_crossing_water_and_resuming_in_air() {
        let mut w = World::new(761);
        let mut env = Environment::default();
        w.set(15, 110, -16, Block::Stone);
        for y in 111..120 {
            w.set(15, y, -16, Block::Air);
        }
        w.set(15, 116, -16, Block::Water);
        w.set(15, 117, -16, Block::Water);
        w.set(15, 120, -16, Block::Gravel);
        env.gravity.schedule(1, [15, 120, -16]);
        let mut resumed = false;
        for t in 1..=40 {
            env.tick_gravity(&mut w, t, &[[13.5, 111., -14.5]]);
            assert!(env.falling_landings.is_empty());
            if !resumed && env.falling.first().is_some_and(|f| f.bottom < 115.) {
                let save = serde_json::to_value(&env).unwrap();
                assert_eq!(save["falling"][0]["touched_water"], true);
                env = serde_json::from_value(save).unwrap();
                resumed = true;
            }
        }
        assert!(resumed && env.falling.is_empty());
        assert_eq!(w.get(15, 111, -16), Block::Gravel);
    }

    #[test]
    fn operator_blocks_gravity_passes_through_light_until_the_landing_cell() {
        let mut w = World::new(761);
        let mut env = Environment::default();
        w.set(15, 110, -16, Block::Barrier);
        w.set(15, 111, -16, Block::Light3);
        w.set(15, 112, -16, Block::Light7);
        w.set(15, 113, -16, Block::Sand);
        env.gravity.schedule(1, [15, 113, -16]);
        for tick in 1..=32 {
            env.tick_gravity(&mut w, tick, &[[13.5, 110., -15.5]]);
        }
        assert_eq!(w.get(15, 110, -16), Block::Barrier);
        assert_eq!(w.get(15, 111, -16), Block::Sand);
        assert_eq!(w.get(15, 112, -16), Block::Light7);
        assert!(env.falling.is_empty() && env.detached.is_empty());
    }

    #[test]
    fn gravity_crosses_zero_and_resumes_below_it() {
        let mut w = World::with_generator(761, Generator::Tall);
        let mut env = Environment::default();
        let pos = [15, 4, -16];
        for y in -5..=4 {
            w.set(15, y, -16, Block::Air);
        }
        w.set(15, -6, -16, Block::Stone);
        assert!(env.set(&mut w, 0, pos, Block::Sand));
        env.update(&mut w, 1, pos, Default::default());
        let mut resumed = false;
        for t in 2..=48 {
            env.tick_gravity(&mut w, t, &[[13.5, 0., -15.5]]);
            if !resumed && env.falling.first().is_some_and(|f| f.bottom < 0.) {
                env = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
                resumed = true;
            }
        }
        assert!(resumed && env.falling.is_empty());
        assert_eq!(w.get(15, 0, -16), Block::Air);
        assert_eq!(w.get(15, -5, -16), Block::Sand);
    }

    #[test]
    fn red_sand_survives_a_checkpoint_mid_fall_without_flattening_the_variant() {
        let mut w = World::new(761);
        let mut resumed = World::new(761);
        let mut env = Environment::default();
        let player = [[15.5, 110., -14.5]];
        let pos = [15, 116, -16];
        for world in [&mut w, &mut resumed] {
            for y in 109..=116 {
                world.set(15, y, -16, Block::Air);
            }
            world.set(15, 108, -16, Block::Stone);
        }
        w.set(15, 116, -16, Block::RedSand);
        env.gravity.schedule(1, pos);
        env.tick_gravity(&mut w, 1, &player);
        assert_eq!(get(&mut w, pos), Block::Air);
        assert_eq!(env.falling.len(), 1);
        assert_eq!(env.falling[0].stack(), Stack::one(163));
        let save = serde_json::to_value(&env).unwrap();
        assert_eq!(save["falling"][0]["id"]["meta"]["material"], 0);
        let mut loaded: Environment = serde_json::from_value(save.clone()).unwrap();
        for t in 2..=48 {
            env.tick_gravity(&mut w, t, &player);
            loaded.tick_gravity(&mut resumed, t, &player);
            assert_eq!(env.falling.len(), loaded.falling.len());
            if loaded.falling.is_empty() {
                break;
            }
            assert_eq!(env.falling[0].bottom, loaded.falling[0].bottom);
        }
        assert_eq!(w.get(15, 109, -16), Block::RedSand);
        assert_eq!(resumed.get(15, 109, -16), Block::RedSand);
        assert!(env.detached.is_empty() && loaded.detached.is_empty());
        for id in [12, 13, 122, 252] {
            let mut older = save.clone();
            older["falling"][0]["id"] = serde_json::json!(id);
            let v = older["falling"][0].as_object_mut().unwrap();
            if id == 252 {
                v.insert("variant".into(), 15.into());
            } else {
                v.remove("variant");
            }
            let decoded: Environment = serde_json::from_value(older).unwrap();
            assert_eq!(decoded.falling[0].id, id);
            assert_eq!(decoded.falling[0].variant, if id == 252 { 15 } else { 0 });
            assert_eq!(
                serde_json::to_value(decoded).unwrap()["falling"][0]["id"],
                id
            );
        }
        for fake in [
            serde_json::json!(163),
            serde_json::json!({"id":163,"meta":{"material":1},"count":1}),
            serde_json::json!(1),
        ] {
            let mut invalid = save.clone();
            invalid["falling"][0]["id"] = fake;
            assert!(serde_json::from_value::<Environment>(invalid).is_err());
        }
        let mut invalid = save;
        invalid["falling"][0]["variant"] = 1.into();
        assert!(serde_json::from_value::<Environment>(invalid).is_err());
    }
}
