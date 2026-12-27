mod refight {
    use super::*;
    use rustcraft_survival::{
        dragon::{Dragon, Phase},
        travel::Dimension,
    };
    pub const AWAY: [f32; 3] = [15.5, 96., 15.5];
    pub const RING: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, -1], [0, 1]];

    pub fn dragon(g: &Game) -> &Dragon {
        g.life.encounter.dragon.as_ref().unwrap()
    }

    pub fn approach(g: &mut Game, y: i32, [x, z]: [i32; 2]) {
        g.player.feet = [(x * 5) as f32 + 0.5, y as f32 + 1., (z * 5) as f32 + 0.5];
        g.player.pitch = -0.68;
        g.player.yaw = (-(x as f32)).atan2(z as f32);
    }

    pub fn place(g: &mut Game, y: i32, side: [i32; 2]) {
        approach(g, y, side);
        let target =
            placement::target(&mut g.world, &g.player, g.actor.pack.items.belt[0]).unwrap();
        assert_eq!(target.hit.0, [side[0] * 3, y, side[1] * 3]);
        g.press(0, Command::Use);
    }

    pub fn defeat(g: &mut Game) {
        for _ in 0..55 {
            let [x, y, z] = dragon(g).head();
            g.player.feet = [x, y - 1.62, z + 1.25];
            g.player.pitch = 0.;
            g.player.yaw = 0.;
            g.press(1, Command::Attack);
            if dragon(g).phase == Phase::Dying(0) {
                break;
            }
            g.player.feet = AWAY;
            g.wait(14);
        }
        assert_eq!(dragon(g).phase, Phase::Dying(0));
        g.player.feet = AWAY;
        g.wait(199);
        g.reload();
        assert_eq!(dragon(g).phase, Phase::Dying(199));
        g.wait(1);
        assert_eq!(dragon(g).phase, Phase::Finished);
    }

    pub fn collect(g: &mut Game, y: i32, expected: u32) {
        // These repositioned inputs skip the descent from the arena.
        g.actor.reset_fall();
        let center = [0.5, y as f32, 0.5];
        let rewards = g.life.encounter.view(center).rewards;
        assert_eq!(rewards.len(), 20);
        for p in rewards {
            g.player.feet = p;
            g.step(None);
        }
        assert!(g.life.encounter.view(center).rewards.is_empty());
        let mut xp = Explorer::default().gear;
        xp.gain(expected);
        assert_eq!(
            (g.actor.gear.levels, g.actor.gear.progress),
            (xp.levels, xp.progress)
        );
    }

    pub fn first_win() -> (Game, i32) {
        let mut g = Game::new(72);
        g.world = World::with_generator(72, rustcraft_voxel::Generator::FurnishedEnd);
        g.actor.journey.dimension = Dimension::End;
        g.actor.pack.items.belt[0] = stack(724, 4);
        g.actor.pack.items.belt[1] = stack(276, 1);
        // Arrive for the last blow with the ten healing crystals already gone.
        let mut d = Dragon::new(72);
        d.health = 1;
        d.crystals = 0;
        g.life.encounter.dragon = Some(d);
        defeat(&mut g);
        let y = (0..120)
            .find(|&y| g.world.get(1, y, 0) == Block::EndPortal)
            .unwrap();
        assert_eq!(g.world.get(0, y + 4, 0), Block::DragonEgg);
        collect(&mut g, y, 12000);
        g.reload();
        (g, y)
    }
}

#[test]
fn dragon_refight_needs_four_crystals() {
    use refight::*;
    let (mut g, y) = first_win();
    g.world.set(3, y + 1, 0, Block::Stone);
    approach(&mut g, y, RING[0]);
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], stack(724, 4));
    g.world.set(3, y + 1, 0, Block::Air);
    for side in [RING[0], RING[0], RING[1], RING[2]] {
        place(&mut g, y, side);
    }
    g.player.feet = AWAY;
    g.wait(605);
    g.reload();
    assert_eq!(g.actor.pack.items.belt[0], stack(724, 1));
    assert_eq!(dragon(&g).summoning_crystals().count(), 3);
    assert_eq!(dragon(&g).ritual_target(72), None);
    assert_eq!(g.world.get(1, y, 0), Block::EndPortal);
    assert_eq!(g.world.get(0, y + 4, 0), Block::DragonEgg);
    place(&mut g, y, RING[3]);
    assert!(g.actor.pack.items.belt[0].is_none());
    assert_eq!(g.world.get(1, y, 0), Block::Air);
    assert_eq!(g.world.get(0, y + 4, 0), Block::Air);
    g.wait(142);
    assert!(dragon(&g).restoring_spike(0));
    g.player.pitch = -0.35;
    g.press(1, Command::Attack);
    g.player.feet = AWAY;
    g.reload();
    g.wait(604);
    assert_eq!(dragon(&g).summoning_crystals().count(), 3);
    assert_eq!(dragon(&g).ritual_target(72), None);
    assert_eq!(g.world.get(1, y, 0), Block::EndPortal);
    assert_eq!(
        dragon(&g).phase,
        rustcraft_survival::dragon::Phase::Finished
    );
    assert!(g.life.encounter.view(AWAY).rewards.is_empty());
}

#[test]
fn dragon_refight_reopens_the_exit_once() {
    use refight::*;
    use rustcraft_survival::{dragon::Phase, progress::Mode};
    let (mut g, y) = first_win();
    for side in RING {
        place(&mut g, y, side);
    }
    assert!(g.actor.pack.items.belt[0].is_none());
    g.player.feet = AWAY;
    g.wait(502);
    g.reload();
    assert_eq!(dragon(&g).crystals.count_ones(), 10);
    g.wait(101);
    assert_eq!(dragon(&g).phase, Phase::Finished);
    assert_eq!(dragon(&g).summoning_crystals().count(), 4);
    g.wait(1);
    assert_eq!(dragon(&g).summoning_crystals().count(), 0);
    assert_eq!(dragon(&g).phase, Phase::Flying);
    assert_eq!(dragon(&g).health, 200);
    assert_eq!(g.world.get(1, y, 0), Block::Air);
    // Follow the moving head without taking contact damage during this run.
    g.actor.mode = Mode::Creative;
    defeat(&mut g);
    g.actor.mode = Mode::Survival;
    assert_eq!(g.world.get(1, y, 0), Block::EndPortal);
    assert_eq!(g.world.get(0, y + 4, 0), Block::Air);
    collect(&mut g, y, 12500);
    let mut gates = Vec::new();
    for x in -96..=96 {
        for z in -96..=96 {
            if g.world.edited_block([x, 75, z]) == Some(Block::EndGateway) {
                gates.push([x, 75, z]);
            }
        }
    }
    assert_eq!(gates.len(), 1);
    assert_eq!(g.world.get(60, 68, 0), Block::EndGateway);
    let [x, h, z] = gates[0];
    g.player.feet = [x as f32 + 0.5, h as f32, z as f32 + 0.5];
    let far = g.step(None).teleport.unwrap();
    assert!(far[0].abs().max(far[2].abs()) > 1008.);
    g.reload();
    assert_eq!(g.step(None).teleport, None);
    g.player.feet = [far[0] - 1., far[1], far[2]];
    let back = g.step(None).teleport.unwrap();
    assert_eq!(back, [x as f32 + 1.5, h as f32, z as f32 + 0.5]);
    g.player.feet = back;
    g.reload();
    g.wait(40);
    assert_eq!(dragon(&g).phase, Phase::Finished);
    assert!(g.life.encounter.view(AWAY).rewards.is_empty());
}
