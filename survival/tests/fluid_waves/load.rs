//! Bounded-work regressions. Real time and GPU measurements are separate.
use super::*;

impl Basin {
    fn assert_quiet(&mut self) {
        let snapshot = serde_json::to_value(&self.life.environment).unwrap();
        for kind in ["water", "lava"] {
            assert_eq!(snapshot[kind].as_array().unwrap().len(), 0, "{kind}");
        }
        assert!(self.life.take_changes().is_empty());
    }
}

#[test]
fn settled_pools_generate_no_edits_or_new_fluid_work_for_a_minute() {
    for material in [Air, Water, Lava] {
        let mut b = Basin::new(Generator::Trials);
        for x in -17..=16 {
            for z in -17..=16 {
                if !(-16..16).contains(&x) || !(-16..16).contains(&z) {
                    b.world.set(x, 110, z, Stone);
                } else if material != Air {
                    b.edit([x, 110, z], material);
                }
            }
        }
        b.step(240);
        b.life.take_changes();
        b.assert_quiet();
        b.step(1200);
        b.assert_quiet();
        for x in -16..16 {
            for z in -16..16 {
                assert_eq!(b.world.get(x, 110, z), material);
            }
        }
    }
}

const TOP: i32 = 122;
const FOOT: i32 = 110;

fn chute(w: &mut World, [x, _, z]: [i32; 3]) {
    for dx in -1..=9 {
        w.set(x + dx, FOOT - 1, z, Stone);
        for s in [-1, 1] {
            w.set(x + dx, FOOT, z + s, Stone);
        }
    }
    for dx in [-1, 9] {
        w.set(x + dx, FOOT, z, Stone);
    }
    for y in FOOT + 1..=TOP {
        for [u, v] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            w.set(x + u, y, z + v, Stone);
        }
    }
}

fn section(w: &World, [x, _, z]: [i32; 3]) -> Vec<Block> {
    (FOOT..=TOP)
        .map(|y| [x, y, z])
        .chain((1..=8).map(|dx| [x + dx, FOOT, z]))
        .map(|p| w.loaded_block(p).unwrap())
        .collect()
}

#[test]
fn thirty_two_falls_of_each_kind_finish_like_isolated_chutes_and_drain() {
    let g = Generator::Trials;
    let isolated = [Water, Lava].map(|liquid| {
        let mut b = Basin::new(g);
        let p = [0, TOP, 0];
        chute(&mut b.world, p);
        b.edit(p, liquid);
        b.step(720);
        let line = section(&b.world, p);
        assert_eq!(
            line.iter().filter(|c| c.is_fluid()).count(),
            if liquid == Water { 20 } else { 16 }
        );
        line
    });

    let mut b = Basin::new(g);
    for x in [-4, -3, 3, 4] {
        for z in -2..=2 {
            b.world.install(ChunkPos { x, z }, Column::empty_for(g));
        }
    }
    let mut inputs = vec![];
    for i in 0..8 {
        for j in 0..8 {
            let p = [(i - 4) * 12, TOP, (j - 4) * 4];
            let k = (i + j) as usize % 2;
            chute(&mut b.world, p);
            inputs.push((p, k));
        }
    }
    for &(p, k) in &inputs {
        b.edit(p, [Water, Lava][k]);
    }
    b.step(60);
    for &([x, _, z], _) in &inputs {
        assert!(b.world.get(x, TOP - 1, z).is_fluid());
    }
    b.step(1080);
    b.life.take_changes();
    b.step(60);
    b.assert_quiet();
    for &(p, k) in &inputs {
        assert_eq!(section(&b.world, p), isolated[k], "{p:?}");
    }
    for &(p, _) in &inputs {
        b.edit(p, Air);
    }
    b.step(1140);
    b.life.take_changes();
    b.step(60);
    b.assert_quiet();
    for &(p, _) in &inputs {
        assert!(
            section(&b.world, p).iter().all(|&cell| cell == Air),
            "{p:?}"
        );
    }
}
