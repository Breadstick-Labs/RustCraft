use rustcraft_survival::{
    Slot, Stack,
    life::{Aim, Body, Cell, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Block::*, Generator, World, player::Player};

const SEED: u64 = 3_905_553;
const CLUSTER: Cell = [-117, 24, 186];
const SUPPORT: Cell = [-116, 24, 186];

struct Dig {
    world: World,
    life: Life,
    actor: Explorer,
    player: Player,
}

impl Dig {
    // Stand on the natural floor one cell inward from a side-mounted crystal.
    // Aim an eighth of a block out from the wall, inside even the smallest bud.
    fn beside(cell @ [x, y, z]: Cell, crystal: Block) -> Self {
        let mut world = World::with_generator(SEED, Generator::Trials);
        assert_eq!(world.block_state(cell), crystal);
        let [dx, _, _] = crystal.amethyst_facing().unwrap();
        assert_eq!(world.get(x - dx, y, z), BuddingAmethyst);
        let mut player = Player::in_world(&world);
        player.relocate([(x + dx) as f32 + 0.5, 23., z as f32 + 0.5]);
        player.yaw = -(dx as f32) * std::f32::consts::FRAC_PI_2;
        player.pitch = (y as f32 + 0.5 - player.eye().y).atan2(1.375);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(257)); // Plain iron pickaxe.
        Self {
            world,
            life,
            actor,
            player,
        }
    }

    fn tick(&mut self) {
        self.player
            .step(&mut self.world, Default::default(), false, 0.05);
        assert!(self.player.grounded());
        self.life.tick(&mut self.world, &[self.player.feet]);
        self.life
            .tick_avatar(&mut self.world, &mut self.actor, &mut self.player, false);
    }

    fn aim(&self) -> Aim {
        Aim {
            feet: self.player.feet,
            direction: self.player.forward().into(),
            slot: self.player.slot,
            hit: None,
            can_place: false,
        }
    }

    fn mine(&mut self, cell: Cell) {
        let before = self.actor.pack.items.clone();
        for tick in 0..=8 {
            self.tick();
            let target =
                placement::target(&mut self.world, &self.player, self.actor.pack.items.belt[0])
                    .unwrap();
            assert_eq!(target.hit.0, cell);
            let aim = Aim {
                hit: Some(target.hit),
                ..self.aim()
            };
            let command = match tick {
                0 => Some(Command::PickBlock),
                1 => Some(Command::Attack),
                _ => None,
            };
            let out = self.life.act_from(
                &mut self.world,
                &mut self.actor,
                aim,
                tick != 0,
                command,
                Some(&self.player),
            );
            assert_eq!(out.changed, (tick == 8).then_some(cell));
            if tick < 8 {
                assert_eq!(self.actor.pack.items, before);
            }
        }
        assert_eq!(self.world.block_state(cell), Air);
    }

    fn reload(&mut self) {
        let mut terrain = Vec::new();
        self.world.snapshot().write_to(&mut terrain).unwrap();
        self.world = World::from_bytes(&terrain).unwrap();
        assert_eq!(self.world.generator(), Generator::Trials);
        let state = serde_json::to_vec(&(&self.life, &self.actor, &self.player)).unwrap();
        (self.life, self.actor, self.player) = serde_json::from_slice(&state).unwrap();
    }

    fn drops(&self) -> Vec<Stack> {
        self.life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect()
    }

    fn check_pack(&self, damage: u16, product: Option<Stack>) {
        let pack = &self.actor.pack;
        assert_eq!(pack.items.belt[0].unwrap().damage(), damage);
        assert_eq!(pack.items.belt[1], product);
        assert!(
            pack.items.belt[2..]
                .iter()
                .chain(&pack.items.bag)
                .all(Option::is_none)
        );
        assert_eq!(pack.cursor, None);
        assert_eq!(pack.grid.slots, [None; 9]);
    }
}

#[test]
fn generated_cluster_yields_one_craft_across_reload_and_its_support_yields_nothing() {
    let mut dig = Dig::beside(CLUSTER, AmethystClusterWest);
    dig.mine(CLUSTER);
    let shards = Stack {
        count: 4,
        ..Stack::one(655)
    };
    assert_eq!(dig.drops(), [shards]);
    dig.reload();
    assert_eq!(dig.world.block_state(CLUSTER), Air);
    assert_eq!(dig.world.block_state(SUPPORT), BuddingAmethyst);
    assert_eq!(dig.drops(), [shards]);
    dig.check_pack(1, None);
    for _ in 0..9 {
        dig.tick();
    }
    dig.check_pack(1, None);
    dig.tick();
    assert!(dig.drops().is_empty());
    dig.check_pack(1, Some(shards));

    let aim = dig.aim();
    for command in [
        Command::Inventory,
        Command::Click(Slot::Belt(1), false),
        Command::Click(Slot::Grid(0), true),
        Command::Click(Slot::Grid(1), true),
        Command::Click(Slot::Grid(3), true),
        Command::Click(Slot::Grid(4), true),
        Command::Click(Slot::CraftResult, false),
        Command::Close,
    ] {
        dig.life
            .act(&mut dig.world, &mut dig.actor, aim, false, Some(command));
    }
    let block = Some(Stack::one(AmethystBlock.launch_id()));
    dig.check_pack(1, block);
    dig.mine(SUPPORT);
    assert!(dig.drops().is_empty());
    dig.reload();
    assert_eq!(dig.world.block_state(CLUSTER), Air);
    assert_eq!(dig.world.block_state(SUPPORT), Air);
    assert!(dig.drops().is_empty());
    dig.check_pack(2, block);
}

#[test]
fn generated_buds_yield_neither_shards_nor_items_without_silk_touch() {
    for (cell, stage) in [
        ([-123, 26, 186], SmallAmethystBudEast),
        ([-117, 27, 186], MediumAmethystBudWest),
        ([-123, 26, 182], LargeAmethystBudEast),
    ] {
        let mut dig = Dig::beside(cell, stage);
        dig.mine(cell);
        assert!(dig.drops().is_empty(), "{stage:?}");
        dig.reload();
        assert_eq!(dig.world.block_state(cell), Air);
        assert!(dig.drops().is_empty(), "{stage:?}");
        dig.check_pack(1, None);
    }
}
