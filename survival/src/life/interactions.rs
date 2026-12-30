//! Inventory, workstation and block interactions. Recheck the block and distance
//! on every click, since another player can remove a station while it is open.
use super::{
    Aim, Block, Cell, Explorer, Feedback, Furnace, Life, Outcome, Pack, Point, Slot, Stack,
    Station, World, at, consume,
};

pub(super) const STATION_REACH_SQUARED: f32 = 6.0 * 6.0;

pub(super) fn guarded_storage(id: u16) -> bool {
    matches!(id, 54 | 239..=241 | 4250 | 4337..=4353)
}

impl super::BookView {
    /// A client-side reader must leave a normal Use press for the host
    /// whenever the aimed block has an action with a book in hand. Lecterns
    /// have their own reading and placement paths.
    pub fn block_takes_use(slot: usize, block: Block) -> bool {
        let id = block.launch_id();
        // An offhand book still gives the empty main hand first use.
        let empty_main = slot & usize::from(super::offhand::LEFT) != 0;
        guarded_storage(id)
            || crate::workshop::Kind::from_id(id).is_some()
            || matches!(id, 23 | 58 | 61 | 62 | 117 | 149 | 210 | 4291 | 4293..=4295 | 4380)
            || matches!(block, Block::EnchantingTable | Block::Jukebox | Block::MillCounter | Block::Waylamp)
            || block.is_hall_fixture()
            || block.automation().is_some()
            || block.is_bed()
            || block.anchor_charges().is_some_and(|n| n != 0)
            || block.sign().is_some()
            || block.is_flower_pot()
            || block.is_wood_shelf()
            || matches!(id, 4327 | 4328)
            || block.copper_statue().is_some()
            || block.bell_state().is_some()
            || block.compost_level() == Some(8)
            || block.cake_slices().is_some()
            || block.berries()
            || matches!(block.sweet_berry_age(), Some(2 | 3))
            || empty_main && (Block::is_logic_item(id) || matches!(block.candle(), Some((_, true))))
            // Wire, notes, doors, switches, repeaters, comparators and sensors.
            || matches!(block.circuit_id(), 25 | 55 | 64 | 69 | 77 | 93 | 94 | 96 | 107 | 228 | 229 | 4284 | 4285)
    }

    /// A support can carry a display. Entities can also be used against
    /// open sky, where no block clips the ordinary interaction ray.
    pub fn foreground_use(
        furnishings: &crate::furnishings::Furnishings,
        subjects: &[super::ActorView],
        world: &mut World,
        player: &super::Player,
        hit: Option<(Cell, Cell)>,
    ) -> bool {
        if hit.is_some_and(|(cell, adjacent)| {
            furnishings
                .frames
                .get(&adjacent)
                .is_some_and(|f| f.support(adjacent) == cell)
                || adjacent == [cell[0], cell[1] + 1, cell[2]]
                    && furnishings.cushions.contains_key(&adjacent)
        }) {
            return true;
        }
        let surface = hit.map(|(cell, _)| cell);
        if super::ActorView::nearest(subjects, world, player, surface).is_some() {
            return true;
        }
        let eye = player.eye().to_array();
        let look = player.forward().to_array();
        let reach = surface
            .and_then(|cell| rustcraft_voxel::player::surface_distance(world, cell, eye, look))
            .unwrap_or(5.)
            .min(5.);
        subjects.iter().any(|e| {
            let super::Body::Vehicle(kind, yaw) = e.body else {
                return false;
            };
            let vehicle = rustcraft_voxel::vehicles::VehicleView {
                id: e.id,
                at: e.at,
                kind,
                yaw,
            };
            !(0..kind.seat_count()).any(|i| vehicle.seat(i) == Some(player.feet))
                && vehicle.target_distance(eye, look, reach).is_some()
        })
    }
}

impl Life {
    pub fn furnace_at(&self, position: Cell) -> Option<&Furnace> {
        self.furnaces
            .iter()
            .find(|entry| entry.0 == position)
            .map(|v| &v.1)
    }

    pub(super) fn forge(&mut self, position: Cell) -> &mut Furnace {
        let index = self
            .furnaces
            .iter()
            .position(|v| v.0 == position)
            .unwrap_or_else(|| {
                self.furnaces.push((position, Furnace::default()));
                self.furnaces.len() - 1
            });
        &mut self.furnaces[index].1
    }

    pub(super) fn click_station(
        &mut self,
        actor: &mut Explorer,
        feet: Point,
        slot: Slot,
        right: bool,
    ) {
        match actor.station {
            Station::Closed => {}
            Station::Horse(_)
            | Station::Chest(_)
            | Station::Hopper(_)
            | Station::ChestCart(_)
            | Station::HopperCart(_)
            | Station::Crafter(..)
            | Station::Dropper(_) => {
                if let Slot::Chest(index) = slot {
                    if actor
                        .pack
                        .cursor
                        .is_some_and(|s| !actor.accepts_slot_item(slot, s))
                    {
                        return;
                    }
                    if self.toggle_slot(actor, index) {
                        return;
                    }
                    if self.shulker_slot(actor, slot)
                        && actor.pack.cursor.is_some_and(Stack::is_shulker_box)
                    {
                        return;
                    }
                    self.shared_slot(
                        &actor.station,
                        actor.personal,
                        &mut actor.ender,
                        index,
                        |dest| {
                            let before = *dest;
                            Pack::transfer(&mut actor.pack.cursor, dest, right);
                            actor.journal.withdrawn(before, *dest);
                        },
                    );
                } else if matches!(slot, Slot::Belt(_) | Slot::Bag(_)) {
                    actor.pack.click(slot, right, false, None);
                }
            }
            Station::Pack => {
                actor
                    .pack
                    .craft_click(slot, right, false, &mut actor.journal);
            }
            Station::Beacon(_) | Station::Loom(_) | Station::Cartography(..) => {
                let allowed = match slot {
                    Slot::Bag(_) | Slot::Belt(_) | Slot::Grid(0) => true,
                    Slot::Grid(1) => !matches!(actor.station, Station::Beacon(_)),
                    Slot::Grid(2) => matches!(actor.station, Station::Loom(_)),
                    _ => false,
                };
                if allowed
                    && actor
                        .pack
                        .cursor
                        .is_none_or(|s| actor.accepts_slot_item(slot, s))
                {
                    actor.pack.click(slot, right, true, None);
                }
            }
            Station::Workshop(_, kind) => {
                if matches!(slot, Slot::Belt(_) | Slot::Bag(_))
                    || matches!(slot,Slot::Grid(i) if i<kind.inputs() && actor.pack.cursor.is_none_or(|s|actor.accepts_slot_item(slot,s)))
                {
                    actor.pack.click(slot, right, true, None);
                }
            }
            Station::Stonecutter(_) => actor.cutter_click(slot, right),
            Station::Table(_) => {
                actor
                    .pack
                    .craft_click(slot, right, true, &mut actor.journal);
            }
            Station::Furnace(position) => {
                if !matches!(
                    slot,
                    Slot::Belt(_)
                        | Slot::Bag(_)
                        | Slot::Fuel
                        | Slot::SmeltInput
                        | Slot::SmeltResult
                ) {
                    return;
                }
                if matches!(slot, Slot::Fuel)
                    && actor
                        .pack
                        .cursor
                        .is_some_and(|s| !actor.accepts_slot_item(slot, s))
                {
                    return;
                }
                if slot == Slot::SmeltResult {
                    self.collect_smelted(actor, position);
                } else {
                    let forge = self.forge(position);
                    let before = (forge.input, forge.fuel);
                    actor.pack.click(slot, right, false, Some(forge));
                    match slot {
                        Slot::SmeltInput => actor.journal.withdrawn(before.0, forge.input),
                        Slot::Fuel => actor.journal.withdrawn(before.1, forge.fuel),
                        _ => {}
                    }
                }
            }
            _ => self.close(actor, feet),
        }
    }

    pub(super) fn use_flower_pot(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        target: Cell,
    ) -> Option<Outcome> {
        let pot = at(world, target);
        if !pot.is_flower_pot() {
            return None;
        }
        let mut out = Outcome::default();
        let held = actor.held(aim.slot);
        if let Some(stack) = held
            && let Some(plant) = crate::placement::block(stack)
            && let Some(filled) = plant.in_flower_pot()
        {
            // A second plant never replaces the first or places next to it.
            // Legacy stack decoding can mask metadata, so require an exact match.
            if pot == Block::FlowerPot
                && stack.valid()
                && stack.meta == u64::from(plant.variant())
                && self.change(world, target, filled)
            {
                if actor.mode != crate::progress::Mode::Creative {
                    consume(actor.held_mut(aim.slot));
                }
                actor.journal.use_item(stack.id);
                out.changed = Some(target);
            }
        } else {
            let plant = pot.potted_plant().and_then(crate::placement::pick)?;
            if self.change(world, target, Block::FlowerPot) {
                if held.is_none() {
                    *actor.held_mut(aim.slot) = Some(plant);
                } else if let Some(left) = actor.pack.items.insert(plant) {
                    self.drop_stack(aim.feet, left);
                }
                out.changed = Some(target);
            }
        }
        Some(out)
    }

    /// After animal care, check interactive blocks before placement.
    /// A handled click does not also eat food or continue mining.
    pub(super) fn use_target(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        held: Option<Stack>,
        out: &mut Outcome,
        player: Option<&super::Player>,
    ) -> bool {
        let item_id = held.map_or(0, |stack| stack.id);
        if let Some((target, _)) = aim.hit
            && (self.use_counter(world, actor, aim, target)
                || self.use_hall(world, actor, aim, target, out))
        {
            return true;
        }
        if let Some((target, position)) = aim.hit {
            if self.use_relic(world, actor, aim, target, held, out) {
                return true;
            }
            let block = at(world, target);
            if block.is_banner() && self.mark_banner(world, actor, aim, target) {
                return true;
            }
            if Block::is_logic_item(block.launch_id())
                && held.is_none()
                && !actor.sneaking_with_item(aim.slot, player)
            {
                if actor.logic_access && self.cycle_logic(world, target, block) {
                    out.changed = Some(target);
                }
                return true;
            }
            if let Some(level) = block.light_level()
                && item_id == 4390
            {
                if actor.mode == crate::progress::Mode::Creative
                    && held.is_some_and(Stack::valid)
                    && super::dist(aim.feet, super::center(target)) <= STATION_REACH_SQUARED
                    && self.change(
                        world,
                        target,
                        Block::light((level + 1) % 16, block.is_waterlogged()),
                    )
                {
                    out.changed = Some(target);
                }
                return true;
            }
            if block.copper_statue().is_some()
                && super::dist(aim.feet, super::center(target)) > STATION_REACH_SQUARED
            {
                return true;
            }
            if self.farm_use(world, actor, aim, (target, position), item_id, out) {
                // Bone meal checks its use effects after consuming one,
                // before Creative restores the stack. The last one is silent.
                if matches!(out.field_action, Some(super::FieldAction::Grow))
                    && held.is_some_and(|s| s.count > 1)
                    && player.is_some_and(|p| p.sneaking)
                {
                    self.avoided_vibration(world, actor, super::cell(aim.feet));
                }
                return true;
            }
            if let Some(statue) = block.copper_statue() {
                // Waxing, scraping and buckets took priority in farm_use.
                if statue.can_reanimate()
                    && crate::equipment(item_id).kind == crate::EquipmentKind::Axe
                {
                    let name = self.statue_names.get(&target).copied();
                    let next = if statue.wet { Block::Water } else { Block::Air };
                    if held.is_some_and(Stack::valid) && self.change(world, target, next) {
                        let [x, y, z] = target;
                        self.spawn_creature(
                            [x as f32 + 0.5, y as f32, z as f32 + 0.5],
                            super::Creature::CopperGolem,
                        );
                        if let Some(name) = name {
                            self.names.insert(self.next_id, name.to_string());
                        }
                        if actor.mode != crate::progress::Mode::Creative {
                            crate::use_tool(actor.held_mut(aim.slot), self.time);
                        }
                        actor.journal.use_item(item_id);
                        out.field_action = Some(super::FieldAction::Scrape);
                        out.changed = Some(target);
                    }
                    return true;
                }
                if !actor.sneaking_with_item(aim.slot, player) {
                    let next = statue.next_pose().block().unwrap();
                    let occupants = super::FarmOccupants {
                        players: &self.growth_players,
                        entities: &self.entities,
                        user: Some(player.map_or(aim.feet, |p| p.feet)),
                    };
                    if !self.placement_blocked(
                        occupants,
                        target,
                        &rustcraft_voxel::shape::at(next, [Block::Air; 4], true),
                    ) && self.change(world, target, next)
                    {
                        out.changed = Some(target);
                    }
                    return true;
                }
            }
            match block.launch_id() {
                // Continue to the item-specific handlers below, even on
                // the empty first pass before an offhand placement.
                _ if actor.sneaking_with_item(aim.slot, player) => {}
                id if guarded_storage(id) => {
                    let personal = at(world, target).launch_id() == 240;
                    let accessible = if personal {
                        self.accessible_halves(world, target).is_some()
                    } else {
                        self.open_storage_for(world, target, Some(actor))
                    };
                    if accessible {
                        actor.personal = personal;
                        self.machines
                            .vibrate_from(world, target, self.time, 10, Some(actor.owner));
                        actor.station = Station::Chest(target);
                        self.anger_piglins(world, actor, aim.feet, player, true);
                        if at(world, target).launch_id() == 239 {
                            actor.trap = self.halves(target);
                            for p in actor.trap.into_iter().flatten() {
                                self.machines.chest_viewer(p, true)
                            }
                        }
                    }
                    return true;
                }
                id @ (4291 | 4293 | 4380) => {
                    self.open_post(actor, target, id);
                    return true;
                }
                id @ 4296..=4300 => {
                    self.open_workshop(actor, target, crate::workshop::Kind::from_id(id).unwrap());
                    return true;
                }
                149 => {
                    self.open_cutter(actor, target);
                    return true;
                }
                58 => {
                    actor.station = Station::Table(target);
                    return true;
                }
                61 | 62 | 4294 | 4295 => {
                    world.retain_furnace(target);
                    actor.station = Station::Furnace(target);
                    self.forge(target);
                    return true;
                }
                26 | 4173 => {
                    self.start_rest(world, actor, target, aim);
                    return true;
                }
                _ => {}
            }
        }
        if matches!(item_id, 323 | 600) {
            *out = self.place_sign(world, actor, aim, player);
            return true;
        }
        if item_id == 816 {
            self.stand_on_surface(world, actor, aim, player);
            return true;
        }
        if item_id == 383 {
            self.egg_on_surface(world, actor, aim, out);
            return true;
        }
        if self.try_placement(world, actor, aim, held, out, player) {
            return true;
        }
        // Explain only a fresh press that did nothing. A ray between
        // the legs still reaches the floor, including a station below.
        let Some(([x, y, z], adjacent)) = aim.hit else {
            return false;
        };
        if held
            .and_then(crate::placement::block)
            .is_some_and(Block::is_bed)
        {
            actor.interaction.tell(Feedback::BedSite, self.time);
            return true;
        }
        if held.is_none()
            && adjacent == [x, y.saturating_add(1), z]
            && crate::travel::Dimension::of(world) == crate::travel::Dimension::Overworld
            && at(world, adjacent).launch_id() == 26
        {
            actor.interaction.tell(Feedback::AimBed, self.time);
            return true;
        }
        false
    }

    pub(super) fn try_placement(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        held: Option<Stack>,
        out: &mut Outcome,
        player: Option<&super::Player>,
    ) -> bool {
        let Some(stack) = held.filter(|&s| crate::placement::block(s).is_some()) else {
            return false;
        };
        if Block::is_logic_item(stack.id) && (!actor.logic_access || !stack.valid()) {
            return false;
        }
        // A granted barrier can be placed in Survival, but cannot
        // absorb a water source without Creative waterlogging privileges.
        if stack.id == 4389
            && actor.mode != crate::progress::Mode::Creative
            && aim
                .hit
                .is_some_and(|(_, cell)| at(world, cell).is_water_source())
        {
            return false;
        }
        // A damaged save can contain an empty stack, even for legacy block IDs.
        if stack.count == 0 || stack.requires_block_palette() && !stack.valid() {
            return false;
        }
        // Old saves can hold the standing and wall block IDs directly.
        // Only portable signs go through place_sign and register a support.
        if matches!(stack.id, 63 | 68)
            || matches!(stack.id, 249 | 250) && !stack.valid()
            || !self.exact_home(stack)
        {
            return false;
        }
        // A press into air still expresses placement intent. Keep it armed
        // while the crosshair moves onto a surface or clears the player.
        actor.placing = Some((actor.acting, aim.slot, stack.id, stack.meta));
        if let Some(hit) = aim.hit
            && let Some(placed) = self.place_stack(world, aim, hit, stack, player)
        {
            self.unpack_home(placed, stack);
            if stack.id == 4328 && stack.meta != 0 {
                self.place_pattern(placed, stack);
            }
            if stack.is_banner() && stack.meta != 0 {
                self.furnishings
                    .banners
                    .insert(placed, Stack { count: 1, ..stack });
            }
            if !at(world, placed).dampens_vibrations() {
                self.machines
                    .vibrate_from(world, placed, self.time, 13, Some(actor.owner));
            }
            consume(actor.held_mut(aim.slot));
            actor.journal.use_item(stack.id);
            actor.placed_block(world, placed);
            // A held repeat can succeed before the first message expires.
            if matches!(
                actor.interaction.notice,
                Some((Feedback::BedSite | Feedback::AimBed, _))
            ) {
                actor.interaction.notice = None;
            }
            out.changed = Some(placed);
            return true;
        }
        false
    }

    pub(super) fn placement_blocked(
        &self,
        occupants: super::FarmOccupants<'_>,
        p: Cell,
        shape: &rustcraft_voxel::shape::Shape,
    ) -> bool {
        use rustcraft_voxel::machines::PressureBody;
        occupants.intersects(|feet, body| body.intersects_shape(feet, p, shape))
            || self.fleet.views().any(|v| {
                let body = if v.kind.boat() {
                    PressureBody::Boat
                } else {
                    PressureBody::Cart
                };
                body.intersects_shape(v.at, p, shape)
            })
    }

    fn place_stack(
        &mut self,
        world: &mut World,
        aim: Aim,
        (target, position): (Cell, Cell),
        held: Stack,
        player: Option<&super::Player>,
    ) -> Option<Cell> {
        // A seed may target a wall beside the bed. Validate the soil at
        // the actual destination after giving stations first use. A saved
        // crop block is also a seed and cannot bypass the initial age.
        let material = crate::placement::block(held)?;
        // Repeat-use cannot replace a light whose level is being adjusted.
        if held.id == 4390 && at(world, target).light_level().is_some() {
            return None;
        }
        if material == Block::Scaffolding {
            if !aim.can_place {
                return None;
            }
            let (p, frame) =
                crate::placement::scaffold_edit(world, (target, position), aim.direction, player)?;
            return self.change(world, p, frame).then_some(p);
        }
        // A second face shares the existing cell, including its water source.
        if material == Block::ResinClump && aim.can_place {
            let old = at(world, position);
            if old.resin_faces() != 0 {
                let (face, _) = crate::placement::prepare(
                    world,
                    material,
                    (target, position),
                    aim.direction,
                    [0.5; 3],
                )?;
                let mask = old.resin_faces() | face.resin_faces();
                let next = Block::resin_clump(mask, old.is_waterlogged());
                return (old != next && self.change(world, position, next)).then_some(position);
            }
        }
        let occupants = super::farming::FarmOccupants {
            players: &self.growth_players,
            entities: &self.entities,
            user: Some(player.map_or(aim.feet, |p| p.feet)),
        };
        if material.is_aquatic_plant() {
            if !aim.can_place {
                return None;
            }
            let p = if material == Block::SeaPickle
                && !player.is_some_and(|p| p.sneaking)
                && matches!(at(world, target).pickle_count(), Some(1..=3))
            {
                target
            } else {
                position
            };
            let next =
                crate::environment::aquatic_placement(world, self.time, target, p, material)?;
            if next.is_solid()
                && self.placement_blocked(
                    occupants,
                    p,
                    &rustcraft_voxel::shape::at(next, [Block::Air; 4], true),
                )
            {
                return None;
            }
            return self.change(world, p, next).then_some(p);
        }
        if material == Block::SculkVein && aim.can_place {
            let old = at(world, position);
            if old.launch_id() == 4334 {
                let face = std::array::from_fn(|i| target[i] - position[i]);
                if !crate::placement::supports(world, target, old, face) {
                    return None;
                }
                let next =
                    Block::sculk_vein(old.sculk_faces().chain([face]), old.is_waterlogged())?;
                return self.change(world, position, next).then_some(position);
            }
        }
        if (material.flower_count().is_some() || material == Block::LeafLitter)
            && aim.can_place
            && !player.is_some_and(|p| p.sneaking)
        {
            for cell in [target, position] {
                let old = at(world, cell);
                if let Some(next) = crate::placement::add_ground_cover(old, material)
                    && crate::environment::plant_supported(world, cell, old)
                {
                    return self.change(world, cell, next).then_some(cell);
                }
            }
        }
        if material == Block::LilyPad
            && (!held.valid() || held.meta != 0 || self.fleet.boat_over(target))
        {
            return None;
        }
        if matches!(
            material,
            Block::Wheat0
                | Block::Carrots
                | Block::Potatoes
                | Block::Beetroots
                | Block::PitcherCrop
                | Block::TorchflowerCrop
                | Block::PumpkinStem
                | Block::MelonStem
                | Block::NetherWart
        ) {
            return (aim.can_place && self.environment.plant(world, self.time, position, material))
                .then_some(position);
        }
        use rustcraft_voxel::shape::WallGrowth;
        if material == Block::Bamboo {
            return (aim.can_place
                && held.valid()
                && self
                    .environment
                    .place_bamboo(world, self.time, position, occupants))
            .then_some(position);
        }
        let blocked =
            |p, shape: &rustcraft_voxel::shape::Shape| self.placement_blocked(occupants, p, shape);
        if material == Block::TurtleEgg
            && aim.can_place
            && !player.is_some_and(|p| p.sneaking)
            && let Some((count @ 1..=3, stage)) = at(world, target).turtle_eggs()
        {
            let cluster = Block::turtle_egg(count + 1, stage);
            return (!blocked(
                target,
                &rustcraft_voxel::shape::at(cluster, [Block::Air; 4], true),
            ) && self.change(world, target, cluster))
            .then_some(target);
        }
        if material.candle().is_some() && aim.can_place && !player.is_some_and(|p| p.sneaking) {
            for cell in [target, position] {
                if let Some(cluster) = crate::placement::add_candle(at(world, cell), material) {
                    let [x, y, z] = cell;
                    if !crate::placement::supports(world, [x, y - 1, z], cluster, [0, -1, 0])
                        || blocked(
                            cell,
                            &rustcraft_voxel::shape::at(cluster, [Block::Air; 4], true),
                        )
                    {
                        return None;
                    }
                    return self.change(world, cell, cluster).then_some(cell);
                }
            }
        }
        // A supporting cube, pane, wall or torch can widen masonry into
        // bodies that are entirely clear of the destination.
        let expands_into_body = |world: &mut World, p, block| {
            WallGrowth::project(p, block, |[x, y, z]| world.get(x, y, z)).blocked(p, blocked)
        };
        if material == Block::SnowLayer {
            use crate::placement::{add_snow, snow_destination, supports_snow};
            let p @ [x, y, z] = snow_destination(at(world, target), target, position);
            if !aim.can_place || !world.contains_y(y) || !supports_snow(world.get(x, y - 1, z)) {
                return None;
            }
            let next = add_snow(at(world, p))?;
            return (!blocked(p, &rustcraft_voxel::shape::at(next, [Block::Air; 4], true))
                && !expands_into_body(world, p, next)
                && self.change(world, p, next))
            .then_some(p);
        }
        if material.is_lower_slab() || material.stair().is_some() || material.is_wall() {
            if !aim.can_place || !held.valid() {
                return None;
            }
            use crate::placement::{self, Edit};
            let hit = (target, position);
            let edit = if let Some(player) = player {
                // Neither half, facing nor corner is trusted from the network.
                let ray = placement::target(world, player, Some(held))?;
                if ray.hit != hit {
                    return None;
                }
                ray.edit?
            } else if material.is_wall() {
                Edit::Wall(placement::wall_edit(world, material, position)?)
            } else if material.stair().is_some() {
                Edit::Stair(placement::stair_edit(
                    world,
                    material,
                    hit,
                    0.,
                    aim.direction,
                )?)
            } else {
                // Scripted commands have a face but no fractional hit.
                Edit::Slab(placement::slab_edit(world, material, hit, 0.)?)
            };
            if edit.blocked(position, blocked) {
                return None;
            }
            let (cell, block) = match edit {
                Edit::Wall(e) => (position, e.placed),
                Edit::Stair(e) => (e.at, e.placed),
                Edit::Slab(e) => (e.at, e.placed),
            };
            return self.change(world, cell, block).then_some(cell);
        }
        let local = if let Some(player) = player
            && (matches!(material.launch_id(), 64 | 71 | 96 | 228 | 229 | 4275)
                || material.lantern_hanging().is_some())
        {
            let (ray, local) = player.target_local(world)?;
            if ray.cell.to_array() != target
                || (ray.previous.to_array() != position
                    && !(target == position && crate::placement::replaceable(at(world, target))))
            {
                return None;
            }
            local
        } else {
            [0.5; 3]
        };
        // Pistons extend toward the placer. Pass the same physical direction
        // to terrain and circuit registration, including on a steep diagonal.
        let direction = crate::placement::placement_direction(material, aim.direction);
        // Replacing grass or snow collapses both aim cells to the destination.
        // Recover the actual face for the chain axis before prepare defaults to Y.
        let face = if (material.is_copper_chain() || material == Block::CreakingHeart)
            && target == position
            && let Some(player) = player
        {
            let ray = player.target(world)?;
            if ray.cell.to_array() != target {
                return None;
            }
            ray.previous.to_array()
        } else {
            target
        };
        if let Some((block, support)) =
            crate::placement::prepare(world, material, (face, position), direction, local)
            && aim.can_place
            && crate::placement::replaceable(at(world, position))
            && (!matches!(
                block.launch_id(),
                64 | 71 | 85 | 96 | 107 | 113 | 210 | 214 | 228 | 229 | 236 | 237 | 249 | 254 | 4163
                    ..=4170 | 4173 | 4174 | 4175 | 4177 | 4179..=4186 | 4200..=4216 | 4246 | 4247 | 4249 | 4252 | 4254 | 4256 | 4275..=4277 | 4284..=4287 | 4288..=4290 | 4301..=4304 | 4309..=4316 | 4320..=4326 | 4328..=4333 | 4337..=4366 | 4373 | 4375..=4378 | 4380 | 4381 | 4385 | 4387 | 4388 | 4389 | 4394..=4400
            ) || !blocked(
                position,
                &rustcraft_voxel::shape::resolve(block, position, true, |q| at(world, q)),
            ))
            && (!block.is_straw_bed()
                || block.bed_partner(position).is_some_and(|(head, other)| {
                    !blocked(
                        head,
                        &rustcraft_voxel::shape::at(other, [Block::Air; 4], true),
                    )
                }))
            && block.door_partner(position).is_none_or(|(top, upper)| {
                !blocked(
                    top,
                    &rustcraft_voxel::shape::at(upper, [Block::Air; 4], true),
                )
            })
            && (!matches!(block.launch_id(), 64 | 71 | 228)
                || (position[1] + 1 < world.max_y()
                    && crate::placement::replaceable(at(
                        world,
                        [position[0], position[1] + 1, position[2]],
                    ))))
            && !expands_into_body(world, position, block)
            && self.change(world, position, block)
        {
            if block.spike_profile().is_some() && !player.is_some_and(|p| p.sneaking) {
                self.environment
                    .join_spikes(world, self.time, position, block);
            }
            if matches!(block.launch_id(), 54 | 239 | 241) {
                let against = player.is_some_and(|p| p.sneaking).then_some(target);
                self.join_chest(world, position, block, against);
            }
            if block == Block::PaleMossCarpet {
                self.environment
                    .grow_moss_fringe(world, self.time, position, false);
            }
            // A bed occupies both cells, but the caller consumes only one item.
            if let Some((head, pillow)) = block.bed_partner(position) {
                self.change(world, head, pillow);
            }
            if let Some((upper, other)) = block.door_partner(position) {
                self.change(world, upper, other);
            } else if let Some((top, upper)) = block.meadow_partner(position) {
                self.change(world, top, upper);
            } else if block.launch_id() == 200 {
                // Both cells were checked in prepare. Preserve each source independently.
                let top = [position[0], position[1] + 1, position[2]];
                let upper = Block::small_leaf(
                    block.plant_turn().unwrap(),
                    true,
                    at(world, top) == Block::Water,
                );
                self.change(world, top, upper);
            }
            if matches!(block.launch_id(), 91 | 4256) {
                self.construct_golem(world, position, false);
            } else if block.launch_id() == 4325 {
                self.construct_wither(world, position, false);
            }
            self.machines.edit(world, position, direction, support);
            if matches!(block.launch_id(), 4329 | 4332) {
                self.machines.sculk_placed(world, position, self.time);
            }
            if block.circuit_id() == 50 {
                self.torches.insert(position);
            }
            return Some(position);
        }

        None
    }
}
