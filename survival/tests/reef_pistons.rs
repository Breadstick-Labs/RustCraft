//! Check a sticky release during the first two ticks and after a full
//! stroke, including a checkpoint between the sampled signal edges.
use rustcraft_survival::{
    Stack,
    life::{Body, Life},
};
use rustcraft_voxel::{Block, World};

type Cell = [i32; 3];
const LEVER: Cell = [13, 111, 15];
const HEAD: Cell = [15, 111, 15];
const FRONT: Cell = [16, 111, 15];
const VISITOR: [f32; 3] = [12.5, 111., 12.5];

struct Circuit {
    world: World,
    life: Life,
    expected_drop: Option<Stack>,
}

impl Circuit {
    fn new(motor: Block) -> Self {
        let mut world = World::new(23);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        world.set(13, 110, 15, Block::Stone);
        for (p, block) in [([14, 111, 15], motor), (LEVER, Block::Lever)] {
            world.set(p[0], p[1], p[2], block);
            life.machines.edit(&mut world, p, [1., 0., 0.], [0, -1, 0]);
        }
        Self {
            world,
            life,
            expected_drop: None,
        }
    }

    fn set(&mut self, p: Cell, block: Block) {
        assert!(self.life.change(&mut self.world, p, block));
    }

    fn read(&mut self, [x, y, z]: Cell) -> Block {
        self.world.get(x, y, z)
    }

    fn step(&mut self) {
        self.life.tick(&mut self.world, &[VISITOR]);
        let mut drops = self.life.entities.iter().filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        });
        assert_eq!(
            drops.next(),
            self.expected_drop,
            "drop on tick {}",
            self.life.time
        );
        assert_eq!(drops.next(), None, "extra drop on tick {}", self.life.time);
    }

    fn edge(&mut self) {
        assert!(
            self.life
                .machines
                .interact(&mut self.world, LEVER, self.life.time)
        );
        self.step();
    }

    fn reload(&mut self) {
        let mut bytes = Vec::new();
        self.world.snapshot().write_to(&mut bytes).unwrap();
        self.world = World::from_bytes(&bytes).unwrap();
        self.life = serde_json::from_slice(&serde_json::to_vec(&self.life).unwrap()).unwrap();
        assert_eq!(self.world.loaded_count(), 0);
    }

    fn pulse(&mut self, width: u64, ahead: Block) {
        self.edge();
        assert_eq!(self.read(HEAD), Block::PistonHeadEast);
        assert_eq!(self.read(FRONT), ahead);
        self.reload();
        for _ in 1..width {
            self.step();
            assert_eq!(self.read(HEAD), Block::PistonHeadEast);
            assert_eq!(self.read(FRONT), ahead);
        }
        self.edge();
        self.reload();
    }
}

#[test]
fn a_sticky_pull_returns_only_surviving_payloads_without_duplicate_drops() {
    use Block::*;
    for width in [1, 2, 3] {
        for (payload, moved) in [
            (Cobweb, Air),
            (WetTubeCoral, Air),
            (WetBrainCoralFan, Air),
            (WetDeadTubeCoral, DeadTubeCoral),
            (DeadFireCoralFan, DeadFireCoralFan),
            (WetDeadBrainCoralFan, DeadBrainCoralFan),
            (BlueStainedGlassPaneWaterlogged, BlueStainedGlassPane),
            (Stone, Stone),
        ] {
            for motor in [Piston, StickyPiston] {
                let mut c = Circuit::new(motor);
                c.set([15, 110, 15], Stone);
                c.set([16, 110, 15], Stone);
                c.set(HEAD, payload);
                // Use a cobweb as a positive control for a single string drop.
                c.expected_drop = (payload == Cobweb).then(|| Stack::one(287));
                c.pulse(width, moved);
                let expected = if motor == StickyPiston && width >= 3 {
                    [moved, Air]
                } else {
                    [Air, moved]
                };
                for _ in 0..3 {
                    assert_eq!(
                        [c.read(HEAD), c.read(FRONT)],
                        expected,
                        "{motor:?} {payload:?} width {width}"
                    );
                    c.step();
                }
            }
        }
    }
}

#[test]
fn an_empty_extension_can_pull_a_wall_fan_but_cannot_leave_it_floating() {
    use Block::*;
    let fan = WetDeadHornCoralWallFanNorth;
    let support_z = HEAD[2] + fan.support().unwrap()[2];
    for width in [1, 2, 3] {
        for backed in [false, true] {
            let mut c = Circuit::new(StickyPiston);
            c.set([16, 111, support_z], Stone);
            if backed {
                c.set([15, 111, support_z], Stone);
            }
            c.set(FRONT, fan);
            c.pulse(width, fan);
            // The pull crosses the seam before the scheduled support check.
            assert_eq!(c.read(HEAD), DeadHornCoralWallFanNorth);
            assert_eq!(c.read(FRONT), Air);
            c.step();
            assert_eq!(
                c.read(HEAD),
                if backed {
                    DeadHornCoralWallFanNorth
                } else {
                    Air
                }
            );
        }
    }
}

#[test]
fn pulling_the_anchor_back_does_not_restore_the_abandoned_growth() {
    use Block::*;
    let above = [15, 112, 15];
    for width in [1, 2, 3] {
        for (fan, remaining) in [
            (WetBrainCoralFan, Water),
            (WetDeadBrainCoralFan, Water),
            (FireCoralFan, Air),
            (DeadFireCoralFan, Air),
        ] {
            let mut c = Circuit::new(StickyPiston);
            c.set(HEAD, Stone);
            c.set(above, fan);
            c.pulse(width, Stone);
            assert_eq!(c.read(HEAD), if width >= 3 { Stone } else { Air });
            assert_eq!(c.read(FRONT), if width >= 3 { Air } else { Stone });
            assert_eq!(c.read(above), remaining, "{fan:?} width {width}");
            c.step();
            assert_eq!(c.read(above), remaining);
        }
    }
}

#[test]
fn pulled_coral_starts_a_fresh_dry_clock_and_checks_for_water_when_due() {
    use Block::*;
    for width in [1, 2, 3] {
        for rescue in [false, true] {
            let mut c = Circuit::new(StickyPiston);
            c.set(HEAD, TubeCoralBlock);
            // Push before even the earliest possible original deadline.
            while c.life.time < 58 {
                c.step();
                let _ = c.life.take_changes();
            }
            c.pulse(width, TubeCoralBlock);
            // A short pulse moves the block only once, so its dry
            // clock starts at extension.
            let (rest, gap, moved) = if width >= 3 {
                (HEAD, FRONT, c.life.time)
            } else {
                (FRONT, HEAD, c.life.time - width)
            };
            let beside = [rest[0], 111, 16];
            assert_eq!(c.read(gap), Air);
            while c.life.time < moved + 59 {
                assert_eq!(c.read(rest), TubeCoralBlock);
                c.step();
            }
            assert_eq!(c.read(rest), TubeCoralBlock);
            if rescue {
                c.set(beside, BlueStainedGlassPaneWaterlogged);
            }
            c.reload();
            while c.life.time < moved + 99 {
                c.step();
            }
            assert_eq!(
                c.read(rest),
                if rescue {
                    TubeCoralBlock
                } else {
                    DeadTubeCoralBlock
                }
            );
        }
    }
}

#[test]
fn pulling_a_reef_payload_reopens_only_its_own_water_outlet() {
    use Block::*;
    let other = [16, 111, 17];
    let mut wrong_arrivals = Vec::new();
    for width in [1, 2, 3] {
        for payload in [
            Stone,
            Rail,
            WetDeadTubeCoralFan,
            DeadTubeCoral,
            DeadBrainCoralFan,
            SpruceGateNorth,
            OpenSpruceGateNorth,
            SpruceTrapdoorNorth,
            OpenSpruceTrapdoorNorth,
            CopperTrapdoor,
            OpenCopperTrapdoor,
        ] {
            let mut c = Circuit::new(StickyPiston);
            // One source, two opposed exits. Start both five-tick waves
            // before extending across the nearer exit on tick two.
            for p in [
                [15, 110, 15],
                [16, 110, 15],
                [16, 110, 16],
                [16, 110, 17],
                [15, 111, 16],
                [17, 111, 16],
            ] {
                c.set(p, Stone);
            }
            c.set(HEAD, payload);
            if matches!(payload.launch_id(), 96 | 107 | 229) {
                c.life
                    .machines
                    .edit(&mut c.world, HEAD, [1., 0., 0.], [0, -1, 0]);
            }
            c.set([16, 111, 16], Water);
            c.step();
            assert_eq!(c.read(FRONT), Air);
            let dry = payload.with_waterlogged(false);
            c.pulse(width, dry);
            if width < 3 {
                // No return stroke opens the nearer exit. The other
                // pending wave must still arrive at its original time.
                assert_eq!(c.read(HEAD), Air);
                assert_eq!(c.read(FRONT), dry);
                while c.life.time < 5 {
                    assert!(!c.read(other).is_water());
                    c.step();
                }
                assert!(c.read(other).is_water());
                assert_eq!(c.read(FRONT).with_waterlogged(false), dry);
                continue;
            }
            assert_eq!(c.read(HEAD), dry);
            assert_eq!(c.read(FRONT), Air);
            let due = c.life.time + 5;
            let mut arrival = None;
            loop {
                if c.read(FRONT).is_water() {
                    arrival.get_or_insert(c.life.time);
                }
                assert_eq!(c.read(other).is_water(), c.life.time >= 5);
                if c.life.time == due {
                    break;
                }
                c.step();
            }
            assert_eq!(c.read(HEAD), dry);
            if arrival != Some(due) {
                wrong_arrivals.push((payload, width, arrival, due));
            }
        }
    }
    assert!(
        wrong_arrivals.is_empty(),
        "payload, width, actual, due {wrong_arrivals:?}"
    );
}

#[test]
fn the_column_above_a_submerged_fan_refills_only_the_vacated_cell() {
    use Block::*;
    for width in [1, 2, 3] {
        for motor in [Piston, StickyPiston] {
            let (fan, gap) = if motor == StickyPiston && width >= 3 {
                (HEAD, FRONT)
            } else {
                (FRONT, HEAD)
            };
            let mut c = Circuit::new(motor);
            for x in [15, 16] {
                c.set([x, 110, 15], Stone);
                c.set([x, 112, 15], Water);
            }
            c.set(HEAD, WetDeadFireCoralFan);
            c.set(FRONT, Water);
            c.pulse(width, DeadFireCoralFan);
            for _ in 0..5 {
                assert_eq!(c.read(fan), DeadFireCoralFan);
                assert_eq!(c.read(gap), Air);
                c.step();
            }
            assert_eq!(c.read(fan), DeadFireCoralFan);
            assert_eq!(c.read(gap), FallingWater);
        }
    }
}

#[test]
fn a_piston_breaks_a_plate_once_and_the_outlet_waits_for_retraction() {
    use Block::*;
    for plate in [
        StonePlate,
        WoodPlate,
        SprucePressurePlate,
        PolishedBlackstonePressurePlate,
        LightWeightedPressurePlate,
        HeavyWeightedPressurePlate,
    ] {
        for motor in [Piston, StickyPiston] {
            let mut c = Circuit::new(motor);
            for p in [
                [15, 110, 15],
                [15, 110, 16],
                [15, 110, 17],
                [14, 111, 16],
                [16, 111, 16],
            ] {
                c.set(p, Stone);
            }
            c.set([15, 111, 16], Water);
            c.step();
            c.set(HEAD, plate);
            c.life
                .machines
                .edit(&mut c.world, HEAD, [1., 0., 0.], [0, -1, 0]);
            c.expected_drop = rustcraft_survival::placement::pick(plate);
            assert!(c.expected_drop.is_some());
            c.pulse(1, Air);
            for tick in 3..=8 {
                assert_eq!(c.life.time, tick);
                assert_eq!(c.read([15, 111, 17]).is_water(), tick >= 5);
                assert_eq!(
                    c.read(HEAD).is_water(),
                    tick >= 8,
                    "{motor:?} {plate:?} tick {tick}"
                );
                c.step();
            }
        }
    }
}

#[test]
fn an_unsupported_fan_breaks_before_a_short_pull_can_recover_it() {
    use Block::*;
    for width in [1, 2, 3] {
        for motor in [Piston, StickyPiston] {
            let mut c = Circuit::new(motor);
            c.set([15, 110, 15], Stone);
            c.set(HEAD, DeadFireCoralFan);
            c.edge();
            assert_eq!(c.read(FRONT), DeadFireCoralFan);
            c.reload();
            for _ in 1..width {
                c.step();
            }
            c.edge();
            c.reload();
            assert_eq!(c.read(HEAD), Air);
            assert_eq!(c.read(FRONT), Air);
            c.step();
        }
    }
}
