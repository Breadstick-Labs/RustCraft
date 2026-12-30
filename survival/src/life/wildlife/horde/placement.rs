use super::*;
use rustcraft_voxel::{ChunkPos, climate::Habitat};

fn offset(draw: u64) -> i32 {
    (7 + (draw % 34) as i32) * (((draw / 34) % 3) as i32 - 1)
}

// Signal sources (including unpowered ones), rails and harmful plants can
// have no collision at the corner but still exclude a ground spawn.
fn excludes_ground_spawn(b: Block) -> bool {
    matches!(
        b.circuit_id(),
        // Rails, wire, switches, torches and repeaters.
        27 | 28 | 66 | 211 | 55 | 69 | 70 | 72 | 75..=77 | 93 | 94
        // Rods, trapped chests, hooks, detectors and other signal sources.
        | 221 | 239 | 247 | 4276 | 4284..=4287 | 4290 | 4329 | 4332
    ) || matches!(b, Block::Cactus | Block::WitherRose | Block::PowderSnow)
        || b.sweet_berry_age().is_some()
}

impl Life {
    pub(super) fn find_reinforcement(
        &self,
        w: &mut World,
        call: &Call,
        kind: Creature,
        players: &[Observer],
    ) -> Option<(Point, u64)> {
        (0..50).find_map(|n| {
            let draw = mix(call.draw ^ 0x6d97_37b2 ^ n);
            let p =
                std::array::from_fn(|i| call.at[i].saturating_add(offset(mix(draw ^ i as u64))));
            self.reinforcement_site(w, p, kind, players, draw)
                .map(|at| (at, draw))
        })
    }

    pub(super) fn reinforcement_site(
        &self,
        w: &mut World,
        p: Cell,
        kind: Creature,
        players: &[Observer],
        draw: u64,
    ) -> Option<Point> {
        use Creature::*;
        let [x, y, z] = p;
        if y <= w.min_y() || y >= w.max_y() - 1 {
            return None;
        }
        let floor = w.loaded_block([x, y - 1, z])?;
        let drowned = kind == Drowned;
        if drowned {
            if !floor.is_water() || !w.loaded_block(p)?.is_water() {
                return None;
            }
        } else if !terrain::spawn_floor(floor) || kind == Pigman && floor == Block::NetherWartBlock
        {
            return None;
        }
        // Reinforcements use the integer corner. Check the whole adult body
        // before a possible young roll, including the adjacent three cells.
        let at = p.map(|n| n as f32);
        let m = Mob::unowned(kind, at, false);
        if players
            .iter()
            .any(|o| o.active && dist(o.pushed_body(w).feet, at) < 49.)
            || !terrain::loaded_space(w, at, m.radius(), m.height())
            || !self.room_for(m)
            || !self.clear_of_travelers(w, m, &[])
        {
            return None;
        }
        for i in x.checked_sub(1)?..=x {
            for j in z.checked_sub(1)?..=z {
                for h in y..=y + 1 {
                    let b = w.loaded_block([i, h, j])?;
                    if b.is_fire()
                        || (b.is_fluid() || b.is_waterlogged()) && !(drowned && b.is_water())
                        || (!drowned && i == x && j == z && excludes_ground_spawn(b))
                    {
                        return None;
                    }
                }
            }
        }
        if kind == Pigman {
            return Some(at);
        }
        if (kind == Husk || kind == Frostbite && w.habitat(x, y, z) != Habitat::IceCaves)
            && !terrain::exposed(w, at)
        {
            return None;
        }
        // A cold light solve samples all eight neighboring columns. Never
        // generate any of them for one of the fifty speculative attempts.
        let center = ChunkPos::at(x, z);
        for x in center.x - 1..=center.x + 1 {
            for z in center.z - 1..=center.z + 1 {
                w.loaded(ChunkPos { x, z })?;
            }
        }
        let dark = if w.generator().is_nether() {
            w.light_at(p, 0) <= 7
        } else {
            let sky = (self.daylight() * 15.).round() as u8;
            w.light_at(p, sky) <= (draw % 8) as u8 && w.light_at(p, 0) == 0
        };
        dark.then_some(at)
    }
}

#[cfg(test)]
#[test]
fn devices_exclude_only_the_selected_ground_spawn_column() {
    use super::tests::arena;
    use Block::*;
    let mut w = arena();
    let l = Life::default();
    let count = w.loaded_count();
    let fits = |w: &mut World| {
        l.reinforcement_site(w, [12, 116, 12], Creature::Zombie, &[], 7)
            .is_some()
    };
    assert!(fits(&mut w));
    for y in [116, 117] {
        for b in [
            RedstoneWire,
            StonePlate,
            DownWoodPlate,
            LightWeightedPressurePlate,
            Lever,
            StoneButton,
            OakButton,
            TripwireHook,
            Rail,
            PoweredRail,
            DetectorRail,
            ActivatorRail,
            LightningRod,
            WitherRose,
            SweetBerryBush,
            PowderSnow,
        ] {
            w.set(12, y, 12, b);
            assert!(!fits(&mut w), "selected {b:?} at {y}");
            w.set(12, y, 12, Air);
            w.set(11, y, 12, b);
            assert!(fits(&mut w), "adjacent {b:?} at {y}");
            w.set(11, y, 12, Air);
        }
        for b in [Tripwire, GrassTuft, IronBars] {
            w.set(12, y, 12, b);
            assert!(fits(&mut w), "clear {b:?} at {y}");
            w.set(12, y, 12, Air);
        }
    }
    assert_eq!(w.loaded_count(), count);
}
