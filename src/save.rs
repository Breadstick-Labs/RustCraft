//! FGLS v2 extends the v1 geology payload with explorer state before the checksum. Numeric fields use little endian. Runs never cross plane boundaries.
use crate::game::Game;
use crate::geology::{CLAY, EROSION_LIMIT, GLASS, neighbors, solid};
use crate::player::{BODY_H, BODY_W, FULL_BREATH, FULL_HEALTH, ITEMS, Player, UNIT};
use crate::world::{CELL_COUNT, H, W, World};
use crate::worldgen;
use crate::worldgen::Terrain;

const MAGIC: &[u8; 4] = b"FGLS";
const VERSION: u32 = 2;
const PLAYER_BYTES: usize = (10 + ITEMS.len()) * 4;
pub(crate) const MAX_SEED: usize = 16 * 1024;
pub(crate) const MAX_BYTES: usize = 36 + PLAYER_BYTES + MAX_SEED + 8 * CELL_COUNT;

fn payload(w: &World, version: u32) -> Vec<u8> {
    let mut bytes = Vec::from(*MAGIC);
    let seed = w.terrain.seed.as_bytes();
    for n in [
        version,
        worldgen::VERSION,
        W as u32,
        H as u32,
        w.tick,
        w.rng,
        seed.len() as u32,
    ] {
        bytes.extend(n.to_le_bytes());
    }
    bytes.extend(seed);
    for plane in [&w.cells, &w.bonds, &w.heat, &w.erosion] {
        for run in plane.chunk_by(|a, b| a == b) {
            for chunk in run.chunks(255) {
                bytes.extend([chunk.len() as u8, chunk[0]]);
            }
        }
    }
    bytes
}

fn sign(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.extend(worldgen::hash(&bytes).to_le_bytes());
    bytes
}

// Keep the original generator/solver fingerprints comparable across save versions.
#[cfg(test)]
pub(crate) fn geology_snapshot(w: &World) -> Vec<u8> {
    sign(payload(w, 1))
}

pub(crate) fn encode(w: &World, p: &Player) -> Vec<u8> {
    let mut bytes = payload(w, VERSION);
    write_player(&mut bytes, p);
    sign(bytes)
}

pub(crate) fn write_player(bytes: &mut Vec<u8>, p: &Player) {
    for v in [p.x, p.y, p.vx, p.vy, p.facing] {
        bytes.extend(v.to_le_bytes());
    }
    for v in [
        p.health,
        p.breath,
        p.selected as u32,
        p.deaths,
        u32::from(p.rescue),
    ] {
        bytes.extend(v.to_le_bytes());
    }
    for count in p.inventory {
        bytes.extend(count.to_le_bytes());
    }
}

pub(crate) fn read_player(input: &mut &[u8]) -> Option<Player> {
    let x = word(input)? as i32;
    let y = word(input)? as i32;
    let vx = word(input)? as i32;
    let vy = word(input)? as i32;
    let facing = word(input)? as i32;
    let health = word(input)?;
    let breath = word(input)?;
    let selected = word(input)? as usize;
    let deaths = word(input)?;
    let rescue = match word(input)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    if !(0..=(W as i32 - BODY_W) * UNIT).contains(&x)
        || !(-32 * UNIT..=(H as i32 - BODY_H) * UNIT).contains(&y)
        || !(-10..=10).contains(&vx)
        || !(-22..=25).contains(&vy)
        || !matches!(facing, -1 | 1)
        || !(1..=FULL_HEALTH).contains(&health)
        || breath > FULL_BREATH
        || selected >= ITEMS.len()
    {
        return None;
    }
    let mut inventory = [0; ITEMS.len()];
    for count in &mut inventory {
        *count = word(input)?;
    }
    if inventory.iter().map(|&n| u64::from(n)).sum::<u64>() > CELL_COUNT as u64 {
        return None;
    }
    Some(Player {
        x,
        y,
        vx,
        vy,
        facing,
        health,
        breath,
        selected,
        deaths,
        rescue,
        inventory,
    })
}

fn word(input: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(*input.split_off(..4)?.as_array()?))
}

fn plane(input: &mut &[u8], limit: u8) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(CELL_COUNT);
    while out.len() < CELL_COUNT {
        let &[count, value] = input.split_off(..2)?.as_array()?;
        if count == 0 || value > limit || usize::from(count) > CELL_COUNT - out.len() {
            return None;
        }
        out.resize(out.len() + usize::from(count), value);
    }
    Some(out)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Game, &'static str> {
    if bytes.len() > MAX_BYTES || bytes.len() < 36 {
        return Err("size");
    }
    let (mut input, tail) = bytes.split_at(bytes.len() - 4);
    if worldgen::hash(input) != u32::from_le_bytes(tail.try_into().unwrap()) {
        return Err("checksum");
    }
    if input.split_off(..4) != Some(MAGIC.as_slice()) {
        return Err("signature");
    }
    let version = word(&mut input).ok_or("version")?;
    if !matches!(version, 1 | VERSION) || word(&mut input) != Some(worldgen::VERSION) {
        return Err("version");
    }
    if word(&mut input) != Some(W as u32) || word(&mut input) != Some(H as u32) {
        return Err("dimensions");
    }
    let tick = word(&mut input).ok_or("tick")?;
    let rng = word(&mut input).filter(|&n| n != 0).ok_or("rng")?;
    let len = word(&mut input).ok_or("seed length")? as usize;
    if !(1..=MAX_SEED).contains(&len) {
        return Err("seed length");
    }
    let seed = std::str::from_utf8(input.split_off(..len).ok_or("seed")?).map_err(|_| "seed")?;
    let cells = plane(&mut input, GLASS).ok_or("materials")?;
    let bonds = plane(&mut input, 15).ok_or("bonds")?;
    let heat = plane(&mut input, u8::MAX).ok_or("heat")?;
    let erosion = plane(&mut input, EROSION_LIMIT - 1).ok_or("erosion")?;
    let player = if version == VERSION {
        Some(read_player(&mut input).ok_or("player")?)
    } else {
        None
    };
    if !input.is_empty() {
        return Err("trailing bytes");
    }
    for i in 0..CELL_COUNT {
        if erosion[i] != 0 && cells[i] != CLAY {
            return Err("erosion");
        }
        if bonds[i] != 0
            && (!solid(cells[i])
                || neighbors(i).iter().any(|&(j, bit, opp)| {
                    bonds[i] & bit != 0 && !j.is_some_and(|j| bonds[j] & opp != 0)
                }))
        {
            return Err("bonds");
        }
    }
    let world = World {
        cells,
        bonds,
        heat,
        erosion,
        tick,
        rng,
        terrain: Terrain::new(seed).into(),
    };
    Ok(match player {
        Some(p) => Game::from_parts(world, p),
        None => Game::new(world),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geology::EMPTY;
    // Exported from the standalone game at 7acdb2c. Continuation checksums were
    // measured by restoring the file into that same build and stepping it.
    #[test]
    fn pr1_export_round_trips_and_continues_identically() {
        let bytes = include_bytes!("../tests/fixtures/edited-v1.faultglass");
        let game = decode(bytes).expect("valid PR 1 save");
        let p = &game.player;
        assert!(p.grounded(&game.world));
        assert_eq!(p.inventory, [0; ITEMS.len()]);
        assert_eq!(p.health, FULL_HEALTH);
        let mut world = game.world;
        assert_eq!(world.terrain.seed, "Orchestrator / review #1");
        assert_eq!(world.tick, 47);
        assert_eq!(geology_snapshot(&world).as_slice(), bytes);
        let mut touched = vec![false; CELL_COUNT];
        for _ in 0..7 {
            world.advance(&mut touched);
        }
        let snapshot = geology_snapshot(&world);
        assert_eq!(world.tick, 54);
        assert_eq!(
            &snapshot[snapshot.len() - 4..],
            &3_600_687_474u32.to_le_bytes()
        );
    }

    #[test]
    fn restored_simulation_continues_bit_for_bit() {
        let mut w = World::generate("Salt 🌊 / ᚠ");
        let mut touched = vec![false; CELL_COUNT];
        for _ in 0..9 {
            w.advance(&mut touched);
        }
        let i = w.cells.iter().position(|&m| m == CLAY).unwrap();
        w.erosion[i] = 3;
        w.heat[i] = 84;
        w.replace_material(i + 1, EMPTY);
        let mut game = Game::new(w);
        game.player.step(&game.world, 1, 0, true);
        game.player.health = 210;
        game.player.breath = 151;
        game.player.inventory[2] = 9;
        game.player.selected = 2;
        let mut copy = decode(&encode(&game.world, &game.player)).unwrap();
        assert_eq!(copy.player, game.player);
        for _ in 0..12 {
            game.advance(-1, 0, false);
            copy.advance(-1, 0, false);
        }
        assert_eq!(game.player, copy.player);
        assert_eq!(game.world, copy.world);
    }

    #[test]
    fn rejects_corrupt_incompatible_and_incomplete_snapshots() {
        let g = Game::new(World::generate("slate"));
        let good = encode(&g.world, &g.player);
        let signed = |mut v: Vec<u8>| {
            let end = v.len() - 4;
            let check = worldgen::hash(&v[..end]);
            v[end..].copy_from_slice(&check.to_le_bytes());
            v
        };
        for (index, value) in [
            (0, 0),
            (4, 3),
            (8, 2),
            (12, 0),
            (28, 0),
            (32, 255),
            (37, 0),
            (38, 255),
        ] {
            let mut v = good.clone();
            v[index] = value;
            assert!(decode(&signed(v)).is_err(), "{index}");
        }
        let player_offset = good.len() - 4 - PLAYER_BYTES;
        for (field, value) in [
            (0, u32::MAX),
            (3, 64),
            (4, 0),
            (5, 0),
            (6, FULL_BREATH + 1),
            (7, 7),
            (9, 2),
            (10, CELL_COUNT as u32 + 1),
        ] {
            let mut v = good.clone();
            let begin = player_offset + field * 4;
            v[begin..begin + 4].copy_from_slice(&value.to_le_bytes());
            assert!(decode(&signed(v)).is_err(), "invalid player field {field}");
        }
        let mut bad = good.clone();
        bad[40] ^= 1;
        assert!(decode(&bad).is_err());
        assert!(decode(&signed(good[..good.len() - 2].to_vec())).is_err());
        let mut extra = good;
        extra.extend([1, 0]);
        assert!(decode(&signed(extra)).is_err());
    }
}
