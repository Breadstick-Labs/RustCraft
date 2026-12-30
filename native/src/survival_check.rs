//! Packaged, deterministic acceptance route. Waypoints skip walking between
//! resources. The inventory begins empty and every world edit is a player action.
use crate::slots;
use anyhow::{Context, Result, ensure};
use rustcraft_survival::{
    Slot,
    life::{Aim, Command, Explorer, Life, Station},
};
use rustcraft_voxel::{Block, World};

type Cell = [i32; 3];
struct Route {
    world: World,
    life: Life,
    actor: Explorer,
    feet: [f32; 3],
    selected: usize,
    hit: Option<(Cell, Cell)>,
}
impl Route {
    fn act(&mut self, cmd: Option<Command>, mine: bool) {
        let aim = Aim {
            feet: self.feet,
            direction: [0., -1., 0.],
            slot: self.selected,
            hit: self.hit,
            can_place: true,
        };
        self.life
            .act(&mut self.world, &mut self.actor, aim, mine, cmd);
    }
    fn tick(&mut self) {
        self.life.tick(&mut self.world, &[self.feet]);
        self.life
            .tick_actor(&mut self.world, &mut self.actor, self.feet, false);
    }
    fn get(&mut self, [x, y, z]: Cell) -> Block {
        self.world.get(x, y, z)
    }
    fn pick_slot(&self, id: u16) -> Result<usize> {
        self.actor
            .pack
            .items
            .belt
            .iter()
            .position(|s| s.is_some_and(|s| s.id == id))
            .with_context(|| format!("Expected item {id} in survival hotbar"))
    }
    fn waypoint(&mut self, [x, y, z]: Cell) {
        self.feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
    }
    fn mine(&mut self, p: Cell) -> Result<()> {
        let [x, y, z] = p;
        self.hit = Some((p, [x, y + 1, z]));
        for _ in 0..900 {
            self.act(None, true);
            if self.get(p) == Block::Air {
                break;
            }
        }
        ensure!(self.get(p) == Block::Air, "Failed to mine {p:?}");
        self.act(None, false);
        if self.feet == [x as f32 + 0.5, (y + 1) as f32, z as f32 + 0.5] {
            // The route skips walking physics. Descend with the shaft so
            // the next pickup isn't on a different floor from our feet.
            self.waypoint(p);
        }
        for _ in 0..12 {
            self.tick();
        }
        Ok(())
    }
    fn use_at(&mut self, p: Cell, into: Cell) {
        self.hit = Some((p, into));
        self.act(Some(Command::Use), false);
    }
    fn click(&mut self, s: Slot, right: bool) {
        self.act(Some(Command::Click(s, right)), false);
    }
    fn transfer(&mut self, id: u16, to: Slot, one: bool) -> Result<()> {
        let from = Slot::Belt(self.pick_slot(id)? as u8);
        self.click(from, false);
        self.click(to, one);
        if self.actor.pack.cursor.is_some() {
            self.click(from, false);
        }
        ensure!(
            self.actor.pack.cursor.is_none(),
            "Cursor failed to return item {id}"
        );
        Ok(())
    }
    fn craft(&mut self, inputs: &[(u8, u16)], id: u16) -> Result<()> {
        for &(grid, item) in inputs {
            self.transfer(item, Slot::Grid(grid), true)?;
        }
        self.click(Slot::CraftResult, false);
        self.pick_slot(id)?;
        Ok(())
    }
    fn place(&mut self, id: u16, target: Cell, face: Cell) -> Result<()> {
        self.selected = self.pick_slot(id)?;
        self.use_at(target, face);
        ensure!(
            self.get(face).launch_id() == id,
            "Could not place {id} at {face:?}"
        );
        Ok(())
    }
}

pub fn run() -> Result<()> {
    let root = tempfile::tempdir()?;
    let seed = 64;
    let (mut slot, world) =
        slots::Slot::create(root.path(), "First night acceptance".into(), seed)?;
    let mut route = Route {
        world,
        life: Life::default(),
        actor: Explorer::default(),
        feet: slot.info.player.feet,
        selected: 0,
        hit: None,
    };
    ensure!(
        route.actor.pack.items.belt.iter().all(Option::is_none),
        "Survival must start empty"
    );
    let spawn = route.world.generator().spawn(seed);
    let mut logs = Vec::new();
    'trees: for radius in 1..=72i32 {
        for x in -radius..=radius {
            for z in -radius..=radius {
                if x.abs().max(z.abs()) != radius {
                    continue;
                }
                let surface = route.world.surface(x, z).height;
                for y in surface..=surface + 2 {
                    if (surface - spawn[1]).abs() <= 8 && route.get([x, y, z]) == Block::Log {
                        logs.push(([x, y, z], surface + 1));
                        if logs.len() == 6 {
                            break 'trees;
                        }
                    }
                }
            }
        }
    }
    ensure!(logs.len() == 6, "Seeded route has no nearby forest");
    for (p, ground) in logs {
        // Stay on the ground while mining successive logs in one tree.
        route.waypoint([p[0] + 1, ground, p[2]]);
        route.mine(p)?;
    }
    ensure!(
        route
            .actor
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .filter(|stack| stack.id == 17)
            .map(|stack| stack.count as usize)
            .sum::<usize>()
            == 6,
        "Collect all six logs before leaving the forest"
    );
    route.act(Some(Command::Inventory), false);
    for _ in 0..4 {
        route.craft(&[(0, 17)], 5)?;
    }
    route.craft(&[(0, 5), (1, 5), (3, 5), (4, 5)], 58)?;
    route.craft(&[(0, 5), (3, 5)], 280)?;
    route.act(Some(Command::Close), false);

    let [x, base_y, z] = spawn;
    route.waypoint([x, base_y, z]);
    let table = [x + 1, base_y, z];
    route.place(58, [table[0], base_y - 1, z], table)?;
    route.use_at(table, [table[0], base_y + 1, z]);
    ensure!(
        matches!(route.actor.station, Station::Table(_)),
        "Crafting table did not open"
    );
    route.craft(&[(0, 5), (1, 5), (2, 5), (4, 280), (7, 280)], 270)?;
    route.act(Some(Command::Close), false);
    route.selected = route.pick_slot(270)?;

    // A one-cell entrance becomes the roof after the underground room is lit.
    let shaft = [x - 1, base_y - 1, z];
    let mut depth = shaft[1];
    let mut stone = 0;
    while depth > 5 && stone < 12 {
        let p = [shaft[0], depth, z];
        route.waypoint([shaft[0], depth + 1, z]);
        match route.get(p) {
            Block::Air => {}
            Block::Stone => {
                route.mine(p)?;
                stone += 1;
            }
            b if b.is_solid() => route.mine(p)?,
            b => anyhow::bail!("Seeded shaft met {b:?}"),
        }
        depth -= 1;
    }
    ensure!(stone == 12, "Need cobblestone for furnace and shelter");
    route.waypoint([x, base_y, z]);
    route.use_at(table, [table[0], base_y + 1, z]);
    route.craft(
        &[
            (0, 4),
            (1, 4),
            (2, 4),
            (3, 4),
            (5, 4),
            (6, 4),
            (7, 4),
            (8, 4),
        ],
        61,
    )?;
    route.act(Some(Command::Close), false);
    let furnace = [x, base_y, z + 1];
    route.place(61, [x, base_y - 1, z + 1], furnace)?;
    route.use_at(furnace, [x, base_y + 1, z + 1]);
    route.transfer(17, Slot::SmeltInput, true)?;
    route.transfer(5, Slot::Fuel, true)?;
    for _ in 0..204 {
        route.tick();
    }
    ensure!(
        route.get(furnace).launch_id() == 62 && route.get(furnace).emission() == 13,
        "Burning furnace did not light the shelter"
    );
    route.click(Slot::SmeltResult, false);
    if route.actor.pack.cursor.is_some() {
        let empty = route
            .actor
            .pack
            .items
            .belt
            .iter()
            .position(Option::is_none)
            .context("Output needs an empty slot")?;
        route.click(Slot::Belt(empty as u8), false);
    }
    route.act(Some(Command::Close), false);
    route.act(Some(Command::Inventory), false);
    route.craft(&[(0, 263), (3, 280)], 50)?;
    route.act(Some(Command::Close), false);

    let floor = [shaft[0], depth, z];
    route.waypoint([shaft[0], depth + 1, z]);
    let torch = [shaft[0], depth + 1, z];
    route.place(50, floor, torch)?;
    let roof = [shaft[0], depth + 3, z];
    route.place(4, [shaft[0] + 1, depth + 3, z], roof)?;
    ensure!(
        route.get(roof) == Block::Cobblestone && route.get(torch) == Block::Torch,
        "Shelter must enclose lit interior"
    );
    let start = route.life.time;
    let sky_start = route.life.world_time();
    for _ in 0..24_000 {
        route.tick();
    }
    ensure!(
        route.actor.vitals.health > 0
            && route.life.time - start == 24_000
            && route.life.world_time() - sky_start == 24_000,
        "Failed to survive one full day and night"
    );

    slot.info.player.feet = route.feet;
    slot.info.life = route.life;
    slot.info.explorer = route.actor;
    let health = slot.info.explorer.vitals.health;
    let elapsed = slot.info.life.time;
    slot.save(&route.world)?;
    drop(slot);
    let (path, _) = slots::list(root.path())?
        .pop()
        .context("Missing survival slot")?;
    let (saved, mut world) = slots::Slot::open(path)?;
    ensure!(
        saved.info.explorer.vitals.health == health && saved.info.life.time == elapsed,
        "Lost survival state"
    );
    ensure!(
        saved
            .info
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 270 && s.damage() > 0),
        "Lost pickaxe wear"
    );
    ensure!(
        world.get(torch[0], torch[1], torch[2]) == Block::Torch
            && world.get(roof[0], roof[1], roof[2]) == Block::Cobblestone
            && world.get(furnace[0], furnace[1], furnace[2]) == Block::Furnace,
        "Lost shelter or furnace on restart"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn placed_creative_variants_survive_reload_and_drop_as_selected() {
        use super::*;
        use rustcraft_survival::{creative, progress::Mode};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("variants.rcvox");
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        let mut route = Route {
            world: World::new(64),
            life: Life::default(),
            actor,
            feet: [0.5, 110., 0.5],
            selected: 0,
            hit: None,
        };
        let mut samples = vec![];
        for (index, &(id, meta)) in creative::PALETTE.iter().enumerate().filter(|(_, entry)| {
            rustcraft_survival::placement::is_block_id(entry.0) && entry.1 != 0
        }) {
            // Leave a gap between samples. Adjacent copper chests would join
            // and share the less weathered finish before the save.
            let i = samples.len() as i32;
            let (x, z) = (2 * (i % 8), 2 * (i / 8));
            let cell = [x, 110, z];
            // A weeping vine needs an overhead anchor. All other plants
            // in this pass grow from the block below the placement.
            let ceiling = id == 158 && meta == 5;
            let support = if ceiling { 111 } else { 109 };
            let soil = if ceiling {
                Block::NetherWartBlock
            } else if id == 158 {
                Block::WarpedNylium
            } else {
                Block::Dirt
            };
            route.world.set(x, support, z, soil);
            route.world.set(x, 110, z, Block::Air);
            route.waypoint([x, 110, z + 1]);
            route.act(Some(Command::Inventory), false);
            route.act(Some(Command::CreativeSlot(index as u16)), false);
            route.act(Some(Command::Close), false);
            route.place(id, [x, support, z], cell).unwrap();
            let stack = creative::stack(index).unwrap();
            samples.push((cell, id, stack.meta));
        }
        route.world.save(&path).unwrap();
        route.world = World::load(&path).unwrap();
        for &(cell @ [x, y, z], id, meta) in &samples {
            let b = route.get(cell);
            if b.is_chest() {
                assert_eq!(b.chest_side(), 0, "paired sample at {cell:?}");
            }
            let variant = if b.is_banner() { 0 } else { meta };
            assert_eq!((b.launch_id(), u64::from(b.variant())), (id, variant));
            route.waypoint([x, y, z + 1]);
            route.hit = Some((cell, [x, y, z + 1]));
            route.act(Some(Command::PickBlock), false);
            let picked = route.actor.pack.items.belt[route.selected].unwrap();
            assert_eq!(
                (picked.id, picked.meta),
                (if id == 43 { 44 } else { id }, meta)
            );
        }
        let &(cell @ [x, y, z], _, _) = samples
            .iter()
            .find(|(_, id, meta)| (*id, *meta) == (35, 14))
            .unwrap();
        route.actor = Explorer::default();
        route.waypoint([x, y, z + 1]);
        route.mine(cell).unwrap();
        let held = route.actor.pack.items.belt[route.pick_slot(35).unwrap()].unwrap();
        assert_eq!(held.meta, 14);
    }
    #[test]
    fn seed_to_lit_shelter_survives_a_night_and_reload() {
        super::run().unwrap();
    }
}
