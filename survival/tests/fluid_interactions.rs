//! Exercise scheduled liquids through placement, player motion and harvesting.
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block::*, ChunkPos, Column, World, player::Player};

fn plot() -> World {
    let mut w = World::new(7);
    w.install(ChunkPos::at(8, 8), Column::empty_for(w.generator()));
    w
}

fn advance(life: &mut Life, w: &mut World, ticks: u64) {
    for _ in 0..ticks {
        life.time += 1;
        life.environment.tick(w, life.time, &[[8.5, 112., 8.5]]);
    }
}

#[test]
fn only_a_dry_sponge_on_a_water_bank_empties_the_pool() {
    for (sponge, source, after, pool) in [
        (Sponge, Water, WetSponge, Air),
        (WetSponge, Water, WetSponge, Water),
        (Sponge, Lava, Sponge, Lava),
    ] {
        let mut w = plot();
        let mut life = Life::default();
        for x in 7..=10 {
            for z in 7..=10 {
                let inside = (8..=9).contains(&x) && (8..=9).contains(&z);
                w.set(x, 109, z, Stone);
                w.set(x, 110, z, if inside { source } else { Stone });
            }
        }
        assert!(life.change(&mut w, [7, 110, 8], sponge));
        advance(&mut life, &mut w, 30);
        assert_eq!(w.get(7, 110, 8), after);
        for x in 8..=9 {
            for z in 8..=9 {
                assert_eq!(w.get(x, 110, z), pool);
            }
        }
    }
}

fn aim(w: &mut World, p: &mut Player, a: &Explorer, height: i32, pitch: f32) -> Aim {
    let eye_height = p.eye().y - p.feet[1];
    p.relocate([8.5, height as f32 + 0.5 - eye_height, 10.5]);
    p.yaw = 0.;
    p.pitch = pitch;
    let target = placement::target(w, p, a.pack.items.belt[p.slot]).unwrap();
    Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        can_place: target.clear_of(p),
        hit: Some(target.hit),
    }
}

#[test]
fn a_hand_planted_waterfall_returns_one_source_per_cut_kelp_segment() {
    // Each horizontal scoop starts in a fresh fall. The original supply
    // remains overhead, out of reach of the bucket ray.
    for scoop in 110..=113 {
        let mut w = plot();
        let mut life = Life::default();
        let mut p = Player::in_world(&w);
        let mut actor = Explorer::default();
        w.set(8, 109, 8, Stone);
        for y in 110..=114 {
            for [x, z] in [[7, 8], [9, 8], [8, 7]] {
                w.set(x, y, z, Stone);
            }
        }
        w.set(8, 114, 9, Stone);
        assert!(life.change(&mut w, [8, 114, 8], Water));
        advance(&mut life, &mut w, 20);
        for y in 110..=113 {
            assert_eq!(w.get(8, y, 8), FallingWater);
        }
        let site = [8, scoop, 8];
        let take = |life: &mut Life, w: &mut World, p: &mut Player, actor: &mut Explorer| {
            actor.pack.items.belt[0] = Some(Stack::one(325));
            let ray = aim(w, p, actor, scoop, 0.);
            assert_eq!(ray.hit.unwrap().0, site);
            life.act_from(w, actor, ray, false, Some(Command::Use), Some(p))
                .changed
        };
        assert_eq!(take(&mut life, &mut w, &mut p, &mut actor), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(325)));
        for y in 110..=113 {
            actor.pack.items.belt[0] = Some(Stack::one(4279));
            // Aim slightly lower at the short tip than at the flat floor.
            let pitch = if y == 110 { -0.25 } else { -0.36 };
            let ray = aim(&mut w, &mut p, &actor, y, pitch);
            assert_eq!(ray.hit, Some(([8, y - 1, 8], [8, y, 8])));
            let out = life.act_from(&mut w, &mut actor, ray, false, Some(Command::Use), Some(&p));
            assert_eq!(out.changed, Some([8, y, 8]));
            assert!(actor.pack.items.belt[0].is_none());
            assert!(w.get(8, y, 8).kelp_age().is_some());
        }
        advance(&mut life, &mut w, 5);
        for y in 110..=113 {
            assert!(w.get(8, y, 8).water_material().is_water_source());
        }
        let cut = aim(&mut w, &mut p, &actor, 110, 0.);
        assert!((0..30).any(|_| {
            life.act_from(&mut w, &mut actor, cut, true, None, Some(&p))
                .changed
                == Some([8, 110, 8])
        }));
        advance(&mut life, &mut w, 5);
        for y in 110..=113 {
            assert_eq!(w.get(8, y, 8), Water);
        }
        assert_eq!(take(&mut life, &mut w, &mut p, &mut actor), Some(site));
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(326)));
        assert_eq!(w.get(8, scoop, 8), Air);
        assert_eq!(w.get(8, 114, 8), Water);
    }
}

#[test]
fn six_source_bubbles_move_and_supply_air_until_the_shaft_is_broken() {
    for (base, bubbles) in [(SoulSand, BubbleColumn), (MagmaBlock, BubbleColumnDown)] {
        let mut w = plot();
        let mut life = Life::default();
        for y in 110..=115 {
            for [x, z] in [[7, 8], [9, 8], [8, 7], [8, 9]] {
                w.set(x, y, z, Stone);
            }
            w.set(8, y, 8, Water);
        }
        assert!(life.change(&mut w, [8, 109, 8], base));
        advance(&mut life, &mut w, 20);
        let shaft = |w: &mut World| std::array::from_fn::<_, 6, _>(|i| w.get(8, 110 + i as i32, 8));
        assert_eq!(shaft(&mut w), [bubbles; 6]);
        let mut player = Player::in_world(&w);
        player.relocate([8.5, 112., 8.5]);
        let mut actor = Explorer::default();
        actor.vitals.air = 120;
        for tick in 1..=5 {
            let before = player.feet[1];
            player.step(&mut w, Default::default(), false, 0.05);
            advance(&mut life, &mut w, 1);
            life.tick_avatar(&mut w, &mut actor, &mut player, false);
            let eye = player.eye().floor().as_ivec3().to_array();
            assert_eq!(w.loaded_block(eye), Some(bubbles));
            assert_eq!(actor.vitals.air, 120 + 4 * tick);
            assert!(player.feet[1] > 110.);
            if base == SoulSand {
                assert!(player.feet[1] > before);
            } else {
                assert!(player.feet[1] < before);
            }
        }
        let gap = [8, 112, 8];
        assert!(life.change(&mut w, gap, Stone));
        advance(&mut life, &mut w, 5);
        assert_eq!(
            shaft(&mut w),
            [bubbles, bubbles, Stone, Water, Water, Water]
        );
        assert!(life.change(&mut w, gap, Air));
        assert!(life.change(&mut w, gap, Water));
        advance(&mut life, &mut w, 20);
        assert_eq!(shaft(&mut w), [bubbles; 6]);
        assert!(life.change(&mut w, [8, 109, 8], Stone));
        advance(&mut life, &mut w, 5);
        assert_eq!(shaft(&mut w), [Water; 6]);
    }
}
