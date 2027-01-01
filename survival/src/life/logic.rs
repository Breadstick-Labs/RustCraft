//! Operator-only tools. Maps can describe settings, never grant permission to
//! execute them. Only an explicit, authenticated configuration arms a block.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

mod command_cart;
mod debug_stick;
mod game_test;
pub use command_cart::CartStatus;
use command_cart::{CartEdit, CartProgram};
pub use debug_stick::notice as debug_notice;

const MAX_COMMANDS: usize = 64;
const SIDE: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Effect {
    Day,
    Night,
}

impl Effect {
    fn hour(self) -> u64 {
        match self {
            Self::Day => 1000,
            Self::Night => 13000,
        }
    }
}

/// Validated before the host resolves the target. Never an executable command string.
#[derive(Clone, Copy, Debug)]
pub struct Edit(Action);

#[derive(Clone, Copy, Debug)]
enum Action {
    Command(Block, bool, bool, Option<Effect>),
    Cart(CartEdit),
    Mode(Block),
    Save(Cell),
    Detect,
    Load,
    Connect,
    SummonKillerRabbit,
    SummonMonster(Creature),
    SummonMannequin(form::DisplayPose),
    SummonSpawnerCart(Option<u16>),
    Inspect,
    Test(game_test::Action),
}

impl Edit {
    pub fn help(input: &str) -> Option<&'static str> {
        match input {
            "" | "help" => Some(
                "/logic command | cart | mode data|save|load|corner | save X Y Z (1–4 above) | detect | load | connect | inspect | summon. Empty-hand Use cycles settings. Try /logic help command, /logic help summon or /logic help items.",
            ),
            "help command" => Some(
                "/logic command impulse|repeat|chain unconditional|conditional power|always day|night|clear. For a minecart use /logic cart day|night|clear|inspect. Re-enter commands after reload.",
            ),
            "help summon" => Some(
                "/logic summon rabbit killer | giant | illusioner | mannequin [standing|crouching|waving|striding] | spawner_minecart [species]. Aim at a clear floor for a creature or mannequin. Aim at a rail for a cart.",
            ),
            "help items" => Some(
                "Use /give Name ID (solo /give @s ID). Barrier 4389, Light 4390 or 4390:0–15, Structure Void 4391, Impulse 4394, Chain 4395, Repeat 4396, Jigsaw 4397, Structure 4398, Test 4399–4400, Cart 836, Stick 837, Book 846:SPYGLASS. No pick for logic.",
            ),
            _ => None,
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        if input.len() > 128 || input.chars().any(char::is_control) {
            return None;
        }
        let words: Vec<_> = input.split_ascii_whitespace().collect();
        let size = |s: &str| match s.as_bytes() {
            [n @ b'1'..=b'4'] => Some(i32::from(n - b'0')),
            _ => None,
        };
        Some(Self(match words.as_slice() {
            ["command", kind, condition, power, effect] => Action::Command(
                match *kind {
                    "impulse" => Block::CommandBlock,
                    "repeat" => Block::RepeatingCommandBlock,
                    "chain" => Block::ChainCommandBlock,
                    _ => return None,
                },
                match *condition {
                    "conditional" => true,
                    "unconditional" => false,
                    _ => return None,
                },
                match *power {
                    "always" => true,
                    "power" => false,
                    _ => return None,
                },
                match *effect {
                    "day" => Some(Effect::Day),
                    "night" => Some(Effect::Night),
                    "clear" => None,
                    _ => return None,
                },
            ),
            ["cart", edit] => Action::Cart(match *edit {
                "day" => CartEdit::Set(Effect::Day),
                "night" => CartEdit::Set(Effect::Night),
                "clear" => CartEdit::Clear,
                "inspect" => CartEdit::Inspect,
                _ => return None,
            }),
            ["mode", mode] => Action::Mode(match *mode {
                "save" => Block::StructureSave,
                "load" => Block::StructureLoad,
                "corner" => Block::StructureCorner,
                "data" => Block::StructureBlock,
                _ => return None,
            }),
            ["save", x, y, z] => Action::Save([size(x)?, size(y)?, size(z)?]),
            ["detect"] => Action::Detect,
            ["load"] => Action::Load,
            ["connect"] => Action::Connect,
            ["summon", "rabbit", "killer"] => Action::SummonKillerRabbit,
            ["summon", "giant"] => Action::SummonMonster(Creature::Giant),
            ["summon", "illusioner"] => Action::SummonMonster(Creature::Illusioner),
            ["summon", "spawner_minecart"] => Action::SummonSpawnerCart(None),
            ["summon", "spawner_minecart", key] => {
                use crate::eggs;
                let egg = match *key {
                    "ender_dragon" => eggs::DRAGON,
                    "tadpole" => eggs::TADPOLE.meta,
                    "zombie_villager" => eggs::ZOMBIE_VILLAGER.meta,
                    _ => Creature::from_key(key)?.egg()?.meta,
                };
                Action::SummonSpawnerCart(Some(egg))
            }
            ["summon", "mannequin"] => Action::SummonMannequin(form::DisplayPose::Standing),
            ["summon", "mannequin", pose] => {
                let i = form::DisplayPose::NAMES.iter().position(|p| p == pose)?;
                Action::SummonMannequin(form::DisplayPose::ALL[i])
            }
            ["inspect"] => Action::Inspect,
            _ => return None,
        }))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    state: u16,
    effect: Effect,
    always: bool,
    success: bool,
    #[serde(skip)]
    armed: bool,
    #[serde(skip)]
    powered: bool,
    #[serde(skip)]
    pending: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Logic {
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "restore"
    )]
    programs: BTreeMap<Cell, Program>,
    #[serde(deserialize_with = "restore_piece")]
    piece: Vec<(Cell, u16)>,
    #[serde(default, skip_serializing_if = "game_test::Tests::empty")]
    tests: game_test::Tests,
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "command_cart::restore"
    )]
    carts: BTreeMap<u64, CartProgram>,
}

fn restore<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Cell, Program>, D::Error> {
    let mut programs = BTreeMap::new();
    for (p, program) in Vec::<(Cell, Program)>::deserialize(d)? {
        if programs.len() >= MAX_COMMANDS
            || !saved_cell(p[1])
            || p[0].unsigned_abs() >= 16_000_000
            || p[2].unsigned_abs() >= 16_000_000
            || Block::from_state_id(program.state)
                .and_then(Block::command)
                .is_none()
            || programs.insert(p, program).is_some()
        {
            return Err(serde::de::Error::custom("Invalid command block record"));
        }
    }
    Ok(programs)
}

// Exact block states only. Never clone a container, actor, redstone device,
// command, protected tile or any block with separate metadata.
fn building_material(b: Block) -> bool {
    matches!(
        b.launch_id(),
        1 | 3..=5 | 17 | 20 | 24 | 35 | 41 | 42 | 45 | 47 | 49 | 89 | 98 | 159 | 4397
    )
}

// Structure Void and holes in older saves carry no instruction. Only an
// explicit air cell may clear terrain, and never as a standalone eraser.
fn piece_cell(b: Block) -> bool {
    b == Block::Air || building_material(b)
}

fn has_material(piece: &[(Cell, u16)]) -> bool {
    piece
        .iter()
        .any(|&(_, state)| state != Block::Air.state_id())
}

fn restore_piece<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<(Cell, u16)>, D::Error> {
    let piece = Vec::<(Cell, u16)>::deserialize(d)?;
    let mut seen = BTreeSet::new();
    for &(offset, state) in &piece {
        if !offset.iter().all(|i| (0..SIDE).contains(i))
            || !seen.insert(offset)
            || !Block::from_state_id(state).is_some_and(piece_cell)
        {
            return Err(serde::de::Error::custom("Invalid structure piece"));
        }
    }
    if !piece.is_empty() && !has_material(&piece) {
        return Err(serde::de::Error::custom("Empty structure piece"));
    }
    Ok(piece)
}

fn shift(a: Cell, b: Cell, sign: i32) -> Cell {
    std::array::from_fn(|i| a[i] + sign * b[i])
}

impl Logic {
    pub(super) fn empty(&self) -> bool {
        self.programs.is_empty()
            && self.carts.is_empty()
            && self.piece.is_empty()
            && self.tests.empty()
    }

    pub(super) fn forget(&mut self, p: Cell) {
        self.programs.remove(&p);
    }

    pub(super) fn output(&self, p: Cell, b: Block) -> u8 {
        u8::from(
            self.programs
                .get(&p)
                .is_some_and(|c| c.state == b.state_id() && c.success),
        )
    }

    fn condition(&self, w: &mut World, p: Cell, front: Cell, conditional: bool) -> bool {
        let rear = shift(p, front, -1);
        !conditional || self.output(rear, at(w, rear)) > 0
    }
}

fn can_edit(actor: &Explorer) -> bool {
    actor.mode == crate::progress::Mode::Creative
        && actor.vitals.health > 0
        && actor.station == Station::Closed
        && actor.mount.is_none()
}

impl Life {
    /// Private single-player only. Dedicated hosts use Operators::run and
    /// never accept an owner flag, target player or target cell from a client.
    pub fn owner_logic(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        player: &Player,
        text: &str,
    ) -> Result<String, &'static str> {
        if !can_edit(actor) || text.len() > 256 || text.chars().any(char::is_control) {
            return Err("Use one line as a Creative owner");
        }
        let text = text.trim();
        let (verb, rest) = text.split_once(' ').unwrap_or((text, ""));
        let rest = rest.trim();
        match verb {
            "/help" | "/?" => Ok(
                "Use /give @s ID for Command Minecart 836, Debug Stick 837, Knowledge Book 846:SPYGLASS, Barrier 4389, Light 4390:8, Structure Void 4391 or a spawn egg (Wither 383:190, Dragon 383:191, Lantern Moth 383:192). Try /logic help items or /test help."
                    .into(),
            ),
            "/give" => {
                const USAGE: &str = "Use /give @s with ID 836, 837, 846:SPYGLASS, 4389–4391 or 4394–4400, a light level like 4390:8, or a special egg like 383:192";
                let token = rest.strip_prefix("@s ").ok_or(USAGE)?;
                let item = if let Some(keys)=token.strip_prefix("846:") {
                    Stack::knowledge_book(keys).ok_or("Use one or two recipe keys, like /give @s 846:SPYGLASS")?
                } else if let Some(number) = token.strip_prefix("4390:") {
                    let level = number
                        .parse::<u8>()
                        .ok()
                        .filter(|&n| n <= 15 && number.bytes().all(|b| b.is_ascii_digit()))
                        .ok_or("Use a light level from 0 to 15, like /give @s 4390:8")?;
                    Stack { meta: u64::from(level) + 1, ..Stack::one(4390) }
                } else if let Some(number)=token.strip_prefix("383:") {
                    let meta=number.parse::<u64>().ok().filter(|&m|crate::eggs::command_only(m) && m.to_string()==number).ok_or(USAGE)?;
                    Stack{meta,..Stack::one(383)}
                } else {
                    let id = token
                        .parse::<u16>()
                        .ok()
                        .filter(|&id| Block::is_operator_item(id) && token == id.to_string())
                        .ok_or(USAGE)?;
                    Stack::one(id)
                };
                if !item.valid() || actor.pack.items.insert(item).is_some() {
                    return Err("Make room in your inventory");
                }
                Ok(format!("Gave 1 of item {token}"))
            }
            "/test" => {
                if rest.is_empty() || rest == "help" {
                    return Ok(Edit::TEST_HELP.into());
                }
                let edit = Edit::parse_test(rest).ok_or("Invalid test action. Use /test help")?;
                self.edit_logic(w, actor, player, &[], edit)
            }
            "/logic" => {
                if let Some(help) = Edit::help(rest) {
                    return Ok(help.into());
                }
                let edit = Edit::parse(rest).ok_or("Invalid edit. Use /logic help")?;
                self.edit_logic(w, actor, player, &[], edit)
            }
            _ => Err("Use /help for Creative commands"),
        }
    }

    /// Host capability, deliberately separate from the serializable Command enum.
    pub fn operator_action(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        mining: bool,
        cmd: Option<Command>,
        player: &Player,
    ) -> Outcome {
        actor.logic_access = can_edit(actor);
        let out = self.act_from(w, actor, aim, mining, cmd, Some(player));
        actor.logic_access = false;
        out
    }

    pub(super) fn cycle_logic(&mut self, w: &mut World, p: Cell, b: Block) -> bool {
        if b.test_mode().is_some() || b.test_status().is_some() {
            return self.use_test(w, p, b);
        }
        let next = if let Some((face, conditional)) = b.command() {
            b.command_pose(face, !conditional)
        } else if let Some(mode) = b.structure_mode() {
            Block::structure((mode + 1) % 4)
        } else if let Some((front, top)) = b.jigsaw() {
            let turn = |[x, y, z]: Cell| [-z, y, x];
            Block::jigsaw_pose(turn(front), turn(top))
        } else {
            return false;
        };
        // Preserve the settings, but never arm a dormant imported program.
        let old = self
            .logic
            .programs
            .get(&p)
            .filter(|c| c.state == b.state_id())
            .cloned();
        if !self.change(w, p, next) {
            return false;
        }
        if let Some(mut c) = old {
            c.state = next.state_id();
            c.pending = None;
            c.success = false;
            self.logic.programs.insert(p, c);
        }
        true
    }

    /// Called only after authenticating the operator. Target and all affected
    /// cells are derived here, never accepted as coordinates from the client.
    pub fn edit_logic(
        &mut self,
        w: &mut World,
        actor: &Explorer,
        player: &Player,
        players: &[Point],
        edit: Edit,
    ) -> Result<String, &'static str> {
        if !can_edit(actor) {
            return Err("Use Creative mode while alive, dismounted and out of menus");
        }
        if let Action::Cart(edit) = edit.0 {
            return self.edit_cart(w, player, edit);
        }
        let hit = player.target(w).ok_or("Aim at a block")?;
        if let Action::SummonSpawnerCart(egg) = edit.0 {
            let kind = rustcraft_voxel::vehicles::VehicleKind::SpawnerCart { egg };
            return self
                .fleet
                .launch(w, kind, hit.cell.to_array(), player.forward().to_array())
                .map(|_| "Summoned a spawner minecart".into())
                .ok_or("Aim at an unoccupied rail");
        }
        if matches!(
            edit.0,
            Action::SummonKillerRabbit | Action::SummonMonster(_) | Action::SummonMannequin(_)
        ) {
            if hit.previous.y != hit.cell.y + 1 {
                return Err("Aim at the top of a block");
            }
            let site = hit.previous.to_array();
            let visitors = std::iter::once(player.feet).chain(players.iter().copied());
            if let Action::SummonMonster(kind) = edit.0 {
                return self.summon_monster(w, site, kind, visitors);
            }
            if let Action::SummonMannequin(pose) = edit.0 {
                return self
                    .place_display(w, site, Creature::Mannequin, pose, player.yaw, visitors)
                    .then(|| "Summoned Mannequin. Use with an empty hand to change pose.".into())
                    .ok_or("Aim at a flat block with room for a mannequin");
            }
            return self.summon_killer_rabbit(w, site, visitors);
        }
        let p = hit.cell.to_array();
        let b = at(w, p);
        match edit.0 {
            Action::Test(action) => return self.edit_test(w, p, b, action),
            Action::Command(kind, conditional, always, effect) => {
                let (front, _) = b.command().ok_or("Aim at a command block")?;
                if effect.is_some()
                    && self.logic.programs.len() >= MAX_COMMANDS
                    && !self.logic.programs.contains_key(&p)
                {
                    return Err("Clear an existing command first");
                }
                let next = kind.command_pose(front, conditional);
                self.change(w, p, next);
                self.logic.forget(p);
                if let Some(effect) = effect {
                    self.logic.programs.insert(
                        p,
                        Program {
                            state: next.state_id(),
                            effect,
                            always,
                            success: false,
                            armed: true,
                            powered: false,
                            pending: None,
                        },
                    );
                }
            }
            Action::Mode(next) if b.structure_mode().is_some() => {
                self.change(w, p, next);
            }
            Action::Save(size) if b == Block::StructureSave => {
                self.capture(w, shift(p, [0, 1, 0], 1), size)?;
            }
            Action::Detect if b == Block::StructureSave => {
                let origin = shift(p, [1; 3], 1);
                let mut found = None;
                for size in cells([SIDE; 3]) {
                    let size = shift(size, [1; 3], 1);
                    if at(w, shift(origin, size, 1)) == Block::StructureCorner
                        && found.replace(size).is_some()
                    {
                        return Err("Multiple opposite corners");
                    }
                }
                self.capture(
                    w,
                    origin,
                    found.ok_or("Set one Corner across the interior on positive X, Y and Z")?,
                )?;
            }
            Action::Load if b == Block::StructureLoad => {
                self.stamp(w, shift(p, [0, 1, 0], 1), players, player.feet)?;
            }
            Action::Connect => {
                let (front, top) = b.jigsaw().ok_or("Aim at a jigsaw block")?;
                let opposite = Block::jigsaw_pose(front.map(|v| -v), top);
                let &(join, _) = self
                    .logic
                    .piece
                    .iter()
                    .find(|(_, state)| *state == opposite.state_id())
                    .ok_or("Save a piece with an opposing, aligned jigsaw first")?;
                self.stamp(w, shift(shift(p, front, 1), join, -1), players, player.feet)?;
            }
            Action::Inspect if Block::is_logic_item(b.launch_id()) => {}
            _ => return Err("Wrong block or mode. Use /logic help"),
        }
        let now = at(w, p);
        if let Some((front, conditional)) = now.command() {
            let settings = self
                .logic
                .programs
                .get(&p)
                .filter(|c| c.state == now.state_id())
                .map_or_else(
                    || "empty".into(),
                    |c| {
                        format!(
                            "{:?}, {}, {}, success {}",
                            c.effect,
                            if c.always { "always" } else { "power" },
                            if c.armed { "armed" } else { "inactive" },
                            u8::from(c.success)
                        )
                    },
                );
            Ok(format!(
                "{} facing {front:?}, conditional {conditional}, {settings}",
                now.launch_id()
            ))
        } else {
            let warning = if matches!(edit.0, Action::Save(_) | Action::Detect | Action::Inspect)
                && self
                    .logic
                    .piece
                    .iter()
                    .any(|&(_, state)| state == Block::Air.state_id())
            {
                ". Air clears basic blocks on load or connect. Structure Void skips them."
            } else {
                ""
            };
            Ok(format!(
                "{now:?}, {} saved cells{warning}",
                self.logic.piece.len()
            ))
        }
    }

    fn capture(&mut self, w: &mut World, origin: Cell, size: Cell) -> Result<(), &'static str> {
        let mut piece = Vec::new();
        for offset in cells(size) {
            let q = shift(origin, offset, 1);
            if !w.contains_y(q[1]) {
                return Err("Piece outside world");
            }
            let b = at(w, q);
            if b == Block::StructureVoid {
                continue;
            }
            if !piece_cell(b) {
                return Err("Only basic building materials and jigsaws can be saved");
            }
            piece.push((offset, b.state_id()));
        }
        if !has_material(&piece) {
            return Err("Empty piece");
        }
        self.logic.piece = piece;
        Ok(())
    }

    // A direct write can precede reconciliation of the previous owner. Leave
    // that record and any detached drops to the ordinary simulation step.
    fn has_piece_conflict(&self, p: Cell) -> bool {
        self.chest(p).is_some()
            || self.shulkers.contains(p)
            || self.hopper(p).is_some()
            || self.furnace_at(p).is_some()
            || self.brewing.iter().any(|(q, _)| *q == p)
            || self.automation.contains_key(&p)
            || self.machines.dispenser_stacks(p).next().is_some()
            || self.machines.primed(self.time).any(|(q, _)| q == p)
            || self.campfires.contains_key(&p)
            || self.earthen_signal(p).is_some()
            || self.library.positions().any(|q| q == p)
            || self.furnishings.records.contains_key(&p)
            || self.furnishings.occupied(p)
            || self.furnishings.attachments.contains_key(&p)
            || self.furnishings.signs.contains_key(&p)
            || self.furnishings.banners.contains_key(&p)
            || self.bee_count(p) > 0
            || self.logic.programs.contains_key(&p)
    }

    fn can_clear_piece_cell(
        &self,
        w: &mut World,
        occupants: FarmOccupants<'_>,
        p: Cell,
        old: Block,
    ) -> bool {
        // Never tear down a portal frame, connector, or anything with
        // attached parts. Check the floor as well as the occupied volume.
        if !building_material(old) || old == Block::Obsidian || old.jigsaw().is_some() {
            return false;
        }
        let shape = rustcraft_voxel::shape::at(old, [Block::Air; 4], true);
        if !shape.full()
            || self.placement_blocked(occupants, p, &shape)
            || self.placement_blocked(occupants, shift(p, [0, 1, 0], 1), &shape)
        {
            return false;
        }
        for axis in 0..3 {
            for direction in [-1, 1] {
                let mut q = p;
                q[axis] += direction;
                // Resolve real neighbors even across an unloaded column seam.
                let neighbor = at(w, q);
                if !(neighbor == Block::Air
                    || neighbor == Block::StructureLoad
                    || building_material(neighbor))
                    || self.furnishings.occupied(q)
                    || self.furnishings.attachments.get(&q) == Some(&p)
                {
                    return false;
                }
            }
        }
        true
    }

    fn stamp(
        &mut self,
        w: &mut World,
        origin: Cell,
        players: &[Point],
        user: Point,
    ) -> Result<(), &'static str> {
        if self.logic.piece.is_empty() {
            return Err("Save a piece first");
        }
        let occupants = FarmOccupants {
            players,
            entities: &self.entities,
            user: Some(user),
        };
        let mut plan = Vec::new();
        for &(offset, state) in &self.logic.piece {
            let q = shift(origin, offset, 1);
            let b = Block::from_state_id(state).ok_or("Invalid piece")?;
            if !w.contains_y(q[1]) {
                return Err("Piece outside world");
            }
            let old = at(w, q);
            if b == Block::Air && old == Block::Air {
                continue;
            }
            let allowed = if b == Block::Air {
                self.can_clear_piece_cell(w, occupants, q, old)
            } else {
                old == Block::Air
                    && !self.placement_blocked(
                        occupants,
                        q,
                        &rustcraft_voxel::shape::at(b, [Block::Air; 4], true),
                    )
            };
            if !allowed || self.has_piece_conflict(q) {
                return Err("Placement obstructed");
            }
            plan.push((q, b));
        }
        if !self.environment.detached.is_empty()
            || !self.environment.grown_nests.is_empty()
            || !self.environment.burned_homes.is_empty()
            || !self.environment.lost_supports.is_empty()
            || self.machines.lost_supports().next().is_some()
        {
            return Err("Wait for pending block changes");
        }
        for (q, b) in plan {
            self.change(w, q, b);
            if b == Block::Air {
                // Inert terrain owns no machine. Wake its neighbors without
                // retiring a stale controller before normal reconciliation.
                self.machines.neighbor_change(q);
            } else {
                self.machines.edit(w, q, [0., 0., 1.], [0, -1, 0]);
            }
        }
        Ok(())
    }

    pub(super) fn step_logic(&mut self, w: &mut World) {
        if self.logic.programs.is_empty() {
            return;
        }
        let mut due = Vec::new();
        self.logic.programs.retain(|&p, c| {
            !c.armed
                || w.loaded_block(p)
                    .or_else(|| w.edited_block(p))
                    .is_some_and(|b| b.state_id() == c.state)
        });
        // Sample the whole circuit before dispatch. BTreeMap gives stable
        // ordering, and the queue carries no work past the next tick.
        for (&p, c) in &self.logic.programs {
            if !c.armed || w.loaded_block(p).is_none() {
                continue;
            }
            let b = at(w, p);
            if b.launch_id() == 4395 {
                continue;
            }
            let (front, conditional) = b.command().unwrap();
            let active = c.always || self.machines.adjacent(w, p) > 0;
            let repeat = b.launch_id() == 4396;
            let satisfied = self.logic.condition(w, p, front, conditional);
            let next = (active && (repeat || !c.powered)).then_some(satisfied);
            due.push((
                p,
                active,
                next,
                c.pending
                    .filter(|_| !repeat || active)
                    .map(|previous| if repeat { satisfied } else { previous }),
            ));
        }
        let mut visited = BTreeSet::new();
        for (p, active, next, pending) in due {
            let c = self.logic.programs.get_mut(&p).unwrap();
            c.pending = next;
            c.powered = active;
            if let Some(condition_met) = pending {
                self.run_program(p, condition_met);
                // Only an executed command starts a chain. Inside a chain,
                // links skipped by their own conditions still pass the trigger on.
                if !condition_met {
                    continue;
                }
                let mut q = p;
                loop {
                    let (front, _) = at(w, q).command().unwrap();
                    q = shift(q, front, 1);
                    let Some(b) = w.loaded_block(q).filter(|b| b.launch_id() == 4395) else {
                        break;
                    };
                    let Some(chain) = self.logic.programs.get(&q).filter(|c| c.armed) else {
                        break;
                    };
                    if !visited.insert(q) {
                        break;
                    }
                    if chain.always || self.machines.adjacent(w, q) > 0 {
                        let (face, conditional) = b.command().unwrap();
                        let success = self.logic.condition(w, q, face, conditional);
                        self.run_program(q, success);
                    }
                }
            }
        }
    }

    fn run_program(&mut self, p: Cell, success: bool) {
        let c = self.logic.programs.get_mut(&p).unwrap();
        c.success = success;
        if success {
            let hour = c.effect.hour();
            self.set_world_time(hour);
        }
    }
}

fn cells([width, height, depth]: Cell) -> impl Iterator<Item = Cell> {
    (0..width).flat_map(move |x| (0..height).flat_map(move |y| (0..depth).map(move |z| [x, y, z])))
}

#[cfg(test)]
mod tests;
