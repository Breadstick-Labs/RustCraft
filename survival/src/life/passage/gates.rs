//! Each victory opens one route. A later route materializes its outer pad
//! on first passage, without generating remote columns during the fight.
use super::*;
use rustcraft_voxel::machines::PressureBody;
use rustcraft_voxel::structures::{
    gateway_destination, gateway_destination_for, gateway_index, gateway_pair, gateway_sites,
    uses_gateway_blocks,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life) struct Route {
    born: u64,
    lift: Option<u8>,
    ready: [u64; 2],
}

const MAX_LIFT: u8 = 48;

impl Route {
    fn cells(self, seed: u64, n: u8) -> Option<[Cell; 2]> {
        let mut pair = gateway_pair(seed, n)?;
        pair[1][1] += i32::from(self.lift.unwrap_or(0));
        Some(pair)
    }
}

pub(in crate::life) fn routes<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> Result<std::collections::BTreeMap<u8, Route>, D::Error> {
    let routes = std::collections::BTreeMap::<u8, Route>::deserialize(de)?;
    if routes
        .iter()
        .any(|(n, r)| !(2..=20).contains(n) || r.lift.is_some_and(|l| l > MAX_LIFT))
    {
        return Err(serde::de::Error::custom("invalid outer gateway"));
    }
    Ok(routes)
}

fn open(time: u64, born: u64, ready: u64) -> bool {
    time >= ready
        && time
            .checked_sub(born)
            .is_some_and(|age| age < 2400 || age % 2400 >= 40)
}

type Beam = Option<(Cell, bool, f32)>;

impl Life {
    pub(crate) fn open_gateway(&mut self, w: &mut World, victory: u8, players: &[Point]) {
        if victory == 1 {
            if let Some(sites) = gateway_sites(w) {
                for p in sites {
                    self.change(w, p, Block::EndGateway);
                }
                self.gateway_birth = Some(self.time);
            }
        } else if uses_gateway_blocks(w.generator())
            && let Some([near, _]) = gateway_pair(w.seed(), victory)
            && self.place_pad(w, near, players, 0).is_some()
        {
            self.extra_gateways.insert(
                victory,
                Route {
                    born: self.time,
                    lift: None,
                    ready: [0; 2],
                },
            );
        }
    }

    fn place_pad(
        &mut self,
        w: &mut World,
        [x, y, z]: Cell,
        players: &[Point],
        max_lift: u8,
    ) -> Option<u8> {
        let space = PressureBody::Creature {
            radius: 1.5,
            height: 3.,
        };
        // A natural chorus crown may cross the planned outer pad. Find
        // three consecutive clear layers above it and remember the height.
        // Never move a route to evade a player edit or an occupied landing.
        let mut clear = 0;
        let mut lift = 0;
        for level in 0..=max_lift + 2 {
            let h = y - 1 + i32::from(level);
            if level == 0 || level > 2 {
                let site = [x as f32 + 0.5, h.max(y + 1) as f32 - 2., z as f32 + 0.5];
                if self.end_occupied(space, site, players.iter().copied()) {
                    return None;
                }
            }
            let mut air = true;
            for i in x - 1..=x + 1 {
                for j in z - 1..=z + 1 {
                    if w.edited_block([i, h, j]).is_some() {
                        return None;
                    }
                    air &= w.get(i, h, j) == Block::Air;
                }
            }
            clear = if air { clear + 1 } else { 0 };
            if clear == 3 {
                lift = level - 2;
                break;
            }
        }
        if clear < 3 {
            return None;
        }
        let y = y + i32::from(lift);
        for i in x - 1..=x + 1 {
            for j in z - 1..=z + 1 {
                self.change(
                    w,
                    [i, y - 1, j],
                    if i == x && j == z {
                        Block::Glowstone
                    } else {
                        Block::Bedrock
                    },
                );
            }
        }
        self.change(w, [x, y, z], Block::EndGateway).then_some(lift)
    }

    /// Cell, creation vs cooldown, and fade intensity. Display the latest
    /// active pair in the existing two-beam view without loading a column.
    pub fn gateway_beams(&self, world: &World) -> [Beam; 2] {
        if !uses_gateway_blocks(world.generator()) {
            return [None; 2];
        }
        let first = self.gateway_birth.map(|born| {
            (
                1,
                Route {
                    born,
                    ready: self.gateway_ready,
                    lift: Some(0),
                },
            )
        });
        for (n, r) in self
            .extra_gateways
            .iter()
            .rev()
            .map(|(&n, &r)| (n, r))
            .chain(first)
        {
            let Some(age) = self.time.checked_sub(r.born) else {
                continue;
            };
            if age >= 200
                && (age < 2400 || age % 2400 >= 40)
                && r.ready.iter().all(|&t| self.time >= t)
            {
                continue;
            }
            let Some(cells) = r.cells(world.seed(), n) else {
                continue;
            };
            let beams = std::array::from_fn(|index| {
                let p = cells[index];
                if world.edited_block(p) != Some(Block::EndGateway) {
                    return None;
                }
                let cooldown = r.ready[index].saturating_sub(self.time);
                let (creation, progress) = if cooldown > 0 {
                    (false, 1. - cooldown.min(40) as f32 / 40.)
                } else if age < 200 {
                    (true, age as f32 / 200.)
                } else if age >= 2400 && age % 2400 < 40 {
                    (false, (age % 2400) as f32 / 40.)
                } else {
                    return None;
                };
                Some((p, creation, (std::f32::consts::PI * progress).sin()))
            });
            if beams.iter().any(Option::is_some) {
                return beams;
            }
        }
        [None; 2]
    }

    pub(in crate::life) fn enter_gateway(&mut self, w: &mut World, feet: Point) -> Option<Point> {
        if !uses_gateway_blocks(w.generator()) {
            return gateway_destination(w, feet);
        }
        let p = crate::life::cell(feet);
        if let Some(index) = gateway_index(p) {
            if !open(self.time, self.gateway_birth?, self.gateway_ready[index]) {
                return None;
            }
            let exit = gateway_destination(w, feet)?;
            self.gateway_ready[index] = self.time.saturating_add(40);
            return Some(exit);
        }
        if self.extra_gateways.is_empty() || w.edited_block(p) != Some(Block::EndGateway) {
            return None;
        }
        let (n, r, mut cells, index) = self.extra_gateways.iter().find_map(|(&n, &r)| {
            let cells = r.cells(w.seed(), n)?;
            let i = cells.iter().position(|&q| p == q)?;
            Some((n, r, cells, i))
        })?;
        if !open(self.time, r.born, r.ready[index]) {
            return None;
        }
        if r.lift.is_none() {
            if index != 0 || w.get(p[0], p[1] - 1, p[2]) != Block::Glowstone {
                return None;
            }
            let players = self.growth_players.clone();
            let lift = self.place_pad(w, cells[1], &players, MAX_LIFT)?;
            self.extra_gateways.get_mut(&n)?.lift = Some(lift);
            cells[1][1] += i32::from(lift);
        }
        let exit = gateway_destination_for(w, feet, cells)?;
        self.extra_gateways.get_mut(&n)?.ready[index] = self.time.saturating_add(40);
        Some(exit)
    }
}
