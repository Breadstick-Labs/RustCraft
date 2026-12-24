//! A bloom starts under the victim. Use the existing environment editor for
//! every conversion so fluids, contacts, save edits and support all agree.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Charge {
    pub(super) at: Cell,
    origin: Cell,
    amount: u16,
    due: u64,
    stalled: u8,
}

fn convertible(b: Block) -> bool {
    use Block::*;
    matches!(b.launch_id(),1..=3|12|13|24|82|87|88|110|121|155|156|172|182..=184|186|187)
        || matches!(
            b,
            Granite
                | Andesite
                | Diorite
                | Tuff
                | Calcite
                | Deepslate
                | DeepslateX
                | DeepslateZ
                | Basalt
                | BasaltX
                | BasaltZ
                | SmoothBasalt
                | Blackstone
                | RedSand
                | RedSandstone
        )
        || b.nylium()
}

fn open(b: Block) -> bool {
    matches!(b, Block::Air | Block::Water) || b.launch_id() == 4334
}

fn exposed(w: &World, p: Cell) -> bool {
    ADJ.into_iter()
        .any(|d| w.loaded_block(add(p, d)).is_some_and(open))
}

impl Environment {
    pub(crate) fn seed_sculk(&mut self, w: &mut World, t: u64, feet: Cell, xp: u32) {
        if xp == 0 {
            return;
        }
        let origin = add(feet, [0, -1, 0]);
        let floor = get(w, origin);
        let mut amount = xp.min(1000) as u16;
        let at = if floor == Block::Sculk {
            origin
        } else if convertible(floor) && exposed(w, origin) {
            self.convert(w, t, origin);
            amount -= 1;
            origin
        } else if self.vein(w, t, feet, [0, -1, 0]) {
            amount -= 1;
            feet
        } else {
            return;
        };
        self.store_charge(Charge {
            at,
            origin,
            amount,
            due: t + 2,
            stalled: 0,
        });
    }

    fn store_charge(&mut self, c: Charge) {
        if c.amount == 0 {
            return;
        }
        if let Some(current) = self.charges.iter_mut().find(|other| other.at == c.at) {
            current.amount = current.amount.saturating_add(c.amount).min(1000);
        } else {
            self.charges.push(c)
        }
    }

    fn vein(&mut self, w: &mut World, t: u64, p: Cell, face: Cell) -> bool {
        let Some(old) = w.loaded_block(p).filter(|&b| open(b)) else {
            return false;
        };
        let backing = add(p, face);
        if w.loaded_block(backing).is_none_or(|b| b == Block::Sculk)
            || !crate::placement::supports(w, backing, Block::SculkVein, face)
        {
            return false;
        }
        let wet = old == Block::Water || old.is_waterlogged();
        let Some(b) = Block::sculk_vein(old.sculk_faces().chain([face]), wet) else {
            return false;
        };
        self.set(w, t, p, b)
    }

    fn convert(&mut self, w: &mut World, t: u64, p: Cell) {
        self.set(w, t, p, Block::Sculk);
        for d in ADJ {
            let q = add(p, d);
            let Some(old) = w.loaded_block(q) else {
                continue;
            };
            if old.launch_id() == 4334 {
                let wet = old.is_waterlogged();
                let rest = old.sculk_faces().filter(|&f| add(q, f) != p);
                let new = Block::sculk_vein(rest, wet).unwrap_or(if wet {
                    Block::Water
                } else {
                    Block::Air
                });
                if old != new {
                    self.set(w, t, q, new);
                }
            }
            if convertible(old) {
                for side in ADJ {
                    self.vein(w, t, add(q, side), side.map(|v| -v));
                }
            }
        }
    }

    pub(super) fn discharge_sculk(&mut self, w: &mut World, t: u64) {
        // Each charge moves at most once on this tick. A stalled charge
        // expires after eight unproductive transfers, including cycles.
        for mut c in std::mem::take(&mut self.charges) {
            if c.due > t || w.loaded_block(c.at).is_none() {
                self.store_charge(c);
                continue;
            }
            if c.amount == 0 || !matches!(get(w, c.at).launch_id(), 4330 | 4334) {
                continue;
            }
            let [x, y, z] = c.at;
            let draw = mix(w.seed()
                ^ t
                ^ (x as u64).rotate_left(17)
                ^ (z as u64).rotate_left(41)
                ^ y as u64);
            let above = add(c.at, [0, 1, 0]);
            let roll = draw % 100;
            if roll < 10
                && get(w, c.at) == Block::Sculk
                && let Some(old) = w.loaded_block(above).filter(|&b| open(b))
                && w.sculk_near(c.origin)
                    .filter(|&([x, y, z], b, _)| {
                        matches!(b.launch_id(), 4329 | 4332 | 4333)
                            && x.abs_diff(c.origin[0]) <= 4
                            && z.abs_diff(c.origin[2]) <= 4
                            && (0..=2).contains(&(y - c.origin[1]))
                    })
                    .take(2)
                    .count()
                    < 2
            {
                let b = if roll == 0 {
                    Block::SculkShrieker
                } else {
                    Block::SculkSensor
                };
                self.set(
                    w,
                    t,
                    above,
                    b.with_waterlogged(old == Block::Water || old.is_waterlogged()),
                );
                c.amount -= 1;
                if c.amount == 0 {
                    continue;
                }
            }
            c.due = t + 2;
            c.stalled += 1;
            let mut directions = ADJ;
            directions.rotate_left((mix(draw) % 6) as usize);
            let mut transfer = None;
            for d in directions {
                let q = add(c.at, d);
                let Some(b) = w.loaded_block(q) else { continue };
                if convertible(b) && exposed(w, q) {
                    self.convert(w, t, q);
                    c.amount -= 1;
                    c.stalled = 0;
                    transfer = Some(q);
                    break;
                }
                if matches!(b.launch_id(), 4330 | 4334) {
                    transfer.get_or_insert(q);
                }
            }
            if let Some(next) = transfer {
                c.at = next;
            }
            if c.stalled < 8 {
                self.store_charge(c)
            }
        }
    }
}

#[test]
fn sculk_charge_saves_spreads_after_two_ticks_and_dies_with_its_host() {
    let mut env = Environment::default();
    let mut w = World::new(123);
    let p = [15, 115, 0];
    let feet = add(p, [0, 1, 0]);
    w.set(15, 115, 0, Block::Dirt);
    w.set(16, 115, 0, Block::Stone);
    w.set(17, 115, 0, Block::Stone);
    env.seed_sculk(&mut w, 0, feet, 5);
    assert_eq!(get(&mut w, p), Block::Sculk);
    assert_eq!(w.get(16, 116, 0), Block::SculkVein);
    env = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
    env.discharge_sculk(&mut w, 1);
    assert_eq!(w.get(16, 115, 0), Block::Stone);
    env.discharge_sculk(&mut w, 2);
    assert_eq!(w.get(16, 115, 0), Block::Sculk);
    assert_eq!(w.get(16, 116, 0), Block::Air);
    env.set(&mut w, 3, [16, 115, 0], Block::Air);
    assert!(env.charges.is_empty());
    env.discharge_sculk(&mut w, 4);
    assert_eq!(w.get(17, 115, 0), Block::Stone);
    env.set(&mut w, 5, p, Block::Obsidian);
    env.set(&mut w, 5, feet, Block::Water);
    env.seed_sculk(&mut w, 5, feet, 1);
    assert_eq!(get(&mut w, p), Block::Obsidian);
    assert_eq!(get(&mut w, feet), Block::SculkVein.with_waterlogged(true));
}

#[test]
fn sculk_vein_anchors_on_every_face_and_releases_water_on_last_loss() {
    let mut env = Environment::default();
    let mut w = World::new(7);
    let p = [15, 116, 0];
    w.set(15, 116, 0, Block::Water);
    for face in ADJ {
        let q = add(p, face);
        let place = |w: &mut World| {
            crate::placement::prepare(w, Block::SculkVein, (q, p), [1., 0., 0.], [0.5; 3])
        };
        assert!(place(&mut w).is_none());
        env.set(&mut w, 0, q, Block::Stone);
        let (b, _) = place(&mut w).unwrap();
        assert_eq!(b, Block::sculk_vein([face], true).unwrap());
    }
    env.set(&mut w, 1, p, Block::sculk_vein(ADJ, true).unwrap());
    for (i, d) in ADJ.into_iter().enumerate() {
        env.set(&mut w, 2, add(p, d), Block::Air);
        env.update(&mut w, 3, p, FarmOccupants::default());
        assert_eq!(
            get(&mut w, p),
            Block::sculk_vein(ADJ[i + 1..].iter().copied(), true).unwrap_or(Block::Water)
        );
    }
}
